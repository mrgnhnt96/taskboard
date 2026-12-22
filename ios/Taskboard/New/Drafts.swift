import Foundation
import Observation

/// What's been written of something new. Sending or deleting it clears the words and keeps where they go.
struct Draft: Codable, Equatable, Sendable {
    /// The goal in the owner's words, or the title of anything else.
    var words = ""
    var detail = ""
    var mac: String?
    var project: String?
    /// Run the goal as soon as it's planned.
    var run = false
    /// Research the idea first.
    var dig = false
    var kind = IssueRow.Kind.bug
    /// The plan that failed, whose words these are.
    var retries: Int?

    var hasWords: Bool { !words.trimmed.isEmpty || !detail.trimmed.isEmpty }

    mutating func clear() {
        words = ""
        detail = ""
        run = false
        dig = false
        retries = nil
    }

    /// Joins what two forms hold, with a blank line between.
    static func mix(_ parts: String...) -> String { parts.map(\.trimmed).filter { !$0.isEmpty }.joined(separator: "\n\n") }

    /// The words as another kind's form holds them. A goal is one text; the others have a title and details.
    func carried(from old: NewThing, to new: NewThing) -> (words: String, detail: String) {
        if new == .goal { return (Draft.mix(words, detail), "") }
        guard old == .goal, let gap = words.range(of: "\n\n") else { return (words, detail) }
        return (String(words[..<gap.lowerBound]), String(words[gap.upperBound...]).trimmed)
    }
}

/// A question in an idea's report.
struct AskPlace: Hashable {
    var idea: IdeaPlace
    var round: Int
    var question: String

    fileprivate var key: String { "\(Self.prefix(idea))\(round) \(question)" }
    fileprivate static func prefix(_ idea: IdeaPlace) -> String { "\(idea.mac) \(idea.ref) " }
}

/// One draft of each kind, kept on this iPhone until it's sent or deleted.
@MainActor @Observable
final class Drafts {
    private var all: [NewThing: Draft] = [:]
    /// What's been answered and not sent, by the question.
    private var answers: [String: String] = [:]
    @ObservationIgnored private let files: Files

    init(_ files: Files) {
        self.files = files
        for thing in NewThing.allCases {
            all[thing] = files.read(Self.name(thing)).flatMap { try? JSONDecoder().decode(Draft.self, from: $0) }
        }
        answers = files.read(Self.answersFile).flatMap { try? JSONDecoder().decode([String: String].self, from: $0) } ?? [:]
    }

    subscript(thing: NewThing) -> Draft {
        get { all[thing] ?? Draft() }
        set {
            guard newValue != all[thing] else { return }
            all[thing] = newValue
            if let data = try? JSONEncoder().encode(newValue) { files.write(data, as: Self.name(thing)) }
        }
    }

    subscript(question: AskPlace) -> String {
        get { answers[question.key] ?? "" }
        set {
            guard newValue != self[question] else { return }
            answers[question.key] = newValue.isEmpty ? nil : newValue
            if let data = try? JSONEncoder().encode(answers) { files.write(data, as: Self.answersFile) }
        }
    }

    /// An answer to one of the idea's questions was left unsent.
    func hasAnswer(to idea: IdeaPlace) -> Bool { answers.contains { $0.key.hasPrefix(AskPlace.prefix(idea)) && !$0.value.trimmed.isEmpty } }

    /// Forgets the answers to an idea that needs none any more.
    func dropAnswers(to idea: IdeaPlace) {
        for key in answers.keys where key.hasPrefix(AskPlace.prefix(idea)) { answers[key] = nil }
        if let data = try? JSONEncoder().encode(answers) { files.write(data, as: Self.answersFile) }
    }

    /// Where something was last written for, when this kind has no place yet.
    var place: (mac: String, project: String)? {
        NewThing.allCases.lazy.compactMap { [all] in
            guard let mac = all[$0]?.mac, let project = all[$0]?.project else { return nil }
            return (mac, project)
        }.first
    }

    private static let answersFile = "answers.json"
    private static func name(_ thing: NewThing) -> String { "\(thing.rawValue).json" }
}

extension Files {
    /// What's been written and not sent. There's no other copy of it.
    static let drafts = Files(folder: .applicationSupportDirectory.appending(path: "Drafts"))
    /// A folder of its own each time.
    static var temporary: Files { Files(folder: .temporaryDirectory.appending(path: "drafts-\(UUID().uuidString)")) }
}

extension String {
    var trimmed: String { trimmingCharacters(in: .whitespacesAndNewlines) }

    /// It in quotes, on one line and cut short, to name what was just sent.
    var quoted: String {
        let line = split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return "“\(line.count > 40 ? line.prefix(39).trimmingCharacters(in: .whitespaces) + "…" : line)”"
    }
}
