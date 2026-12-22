import Foundation

struct IdeaRow: Row {
    enum State: String, OpenWord { case new, digging, reported, planned, shelved, dropped, unknown }

    var ref: String
    var title: String
    var project: String
    var state: State
    var planning: Bool
    var questions: Int
    var goal: String?
    var updatedAt: Date
    var id: String { ref }
}

struct IdeaRest: Decodable, Equatable, Sendable {
    var detail: String?
    var report: IdeaRound?
    var error: String?
    var cut: [String]
}

typealias Idea = Whole<IdeaRow, IdeaRest>

/// One look into an idea, and what it found.
struct IdeaRound: Decodable, Equatable, Sendable {
    struct Report: Decodable, Equatable, Sendable {
        var verdict: String?
        var why: String?
        /// Old reports have none.
        var blocks: [IdeaBlock]?
    }

    var id: Int
    var focus: String?
    var report: Report?
    var sha: String?
    var web: Bool
    var startedAt: Date
    var finishedAt: Date?
    var error: String?
    var source: String?
    var behind: Int?
    var stale: Bool
    var stopped: Bool
    /// A question's id to what the owner said.
    var answers: [String: String]?
}

/// A piece of a report. One this app doesn't know, or can't read, is `unknown`: skip it.
enum IdeaBlock: Decodable, Equatable, Sendable {
    struct Point: Decodable, Equatable, Sendable {
        var short: String
        var detail: String?
        var tag: String?
    }

    struct Choice: Decodable, Equatable, Sendable {
        var name: String
        var pros: [String]
        var cons: [String]
    }

    struct Step: Decodable, Equatable, Sendable {
        var name: String
        var new: Bool?
    }

    struct Place: Decodable, Equatable, Sendable {
        var what: String
        var file: String
    }

    case gist(text: String)
    case scorecard(fit: String?, size: String?, risk: String?)
    case points(title: String?, items: [Point])
    case question(id: String, text: String, choices: [String])
    case compare(lean: String?, options: [Choice])
    case flow(steps: [Step])
    case code(items: [Place])
    case related(refs: [String])
    case unknown

    private enum Key: String, CodingKey {
        case type, text, fit, size, risk, title, items, id, choices, lean, options, steps, refs
    }

    init(from decoder: any Decoder) throws {
        self = (try? Self.read(decoder)) ?? .unknown
    }

    private static func read(_ decoder: any Decoder) throws -> IdeaBlock {
        let box = try decoder.container(keyedBy: Key.self)
        func text(_ key: Key) throws -> String { try box.decode(String.self, forKey: key) }
        func maybe(_ key: Key) throws -> String? { try box.decodeIfPresent(String.self, forKey: key) }
        return switch try text(.type) {
        case "gist": .gist(text: try text(.text))
        case "scorecard": .scorecard(fit: try maybe(.fit), size: try maybe(.size), risk: try maybe(.risk))
        case "points": .points(title: try maybe(.title), items: try box.decode([Point].self, forKey: .items))
        case "question":
            .question(id: try text(.id), text: try text(.text), choices: try box.decodeIfPresent([String].self, forKey: .choices) ?? [])
        case "compare": .compare(lean: try maybe(.lean), options: try box.decode([Choice].self, forKey: .options))
        case "flow": .flow(steps: try box.decode([Step].self, forKey: .steps))
        case "code": .code(items: try box.decode([Place].self, forKey: .items))
        case "related": .related(refs: try box.decode([String].self, forKey: .refs))
        default: .unknown
        }
    }
}

struct IssueRow: Row {
    enum Kind: String, OpenWord { case bug, gap, follow, clean, unknown }

    var ref: String
    var kind: Kind
    var title: String
    var project: String
    var goal: GoalLink?
    var createdAt: Date
    var id: String { ref }
}

struct IssueRest: Codable, Equatable, Sendable {
    var state: String
    var detail: String?
    var said: String?
    var how: String?
    var cut: [String]
}

typealias Issue = Whole<IssueRow, IssueRest>
