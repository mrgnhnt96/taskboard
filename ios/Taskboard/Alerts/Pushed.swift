import Foundation

/// What a notification tells the app besides its words: the payload's `tb`. One of a kind this app doesn't know can't be
/// read, and is left alone.
struct Pushed: Codable, Equatable, Sendable {
    enum What: String, OpenWord {
        case question, design, todo, stage, plan, task, terminal, release, urgent, idle, goal, unknown
    }

    struct Ask: Codable, Equatable, Sendable {
        /// It's a picker in the terminal, answered by choice alone.
        var picker: Bool
        var options: [String]
    }

    var v: Int
    var mac: String
    var kind: AlertKind
    var what: What
    var key: String
    var ref: String?
    var goal: String?
    var plan: Int?
    var ask: Ask?

    init?(_ userInfo: [AnyHashable: Any]) {
        guard let read = Self.read(Self.self, userInfo) else { return nil }
        self = read
    }

    var userInfo: [AnyHashable: Any] {
        guard let data = try? JSONEncoder.phone.encode(self), let tb = try? JSONSerialization.jsonObject(with: data) else { return [:] }
        return ["tb": tb]
    }

    fileprivate static func read<Value: Decodable>(_: Value.Type, _ userInfo: [AnyHashable: Any]) -> Value? {
        guard let tb = userInfo["tb"], JSONSerialization.isValidJSONObject(tb) else { return nil }
        return try? JSONDecoder.phone.decode(Value.self, from: JSONSerialization.data(withJSONObject: tb))
    }

    /// Whether it's about something in the Mac's needs, so it can go once that's no longer there.
    var isInNeeds: Bool {
        switch kind {
        case .question, .approve: true
        case .broken: what != .release && !(what == .plan && ref == nil)
        case .idle, .finished: false
        }
    }

    /// What a tap opens.
    var spot: Place.Spot {
        switch (what, ref, plan) {
        case (.idle, _, _): .readyGoals
        case let (.goal, ref?, _), let (.plan, ref?, _): .goal(ref)
        case let (.plan, nil, plan?): .goalPlan(plan)
        case let (.release, ref?, _): .release(ref)
        default: .needs(key)
        }
    }
}

/// The background push that says things were handled somewhere else.
struct TakenBack: Decodable, Equatable, Sendable {
    var mac: String
    var withdraw: [String]

    init?(_ userInfo: [AnyHashable: Any]) {
        guard let read = Pushed.read(Self.self, userInfo) else { return nil }
        self = read
    }
}

/// A notification as it's shown.
struct Alert: Equatable, Sendable {
    var id: String
    var title: String
    var subtitle: String
    var body: String
    var category: String
    var thread: String
    var pushed: Pushed

    var place: Place { Place(mac: pushed.mac, spot: pushed.spot, title: title, about: subtitle, text: body) }
}

/// What the owner did on the lock screen.
enum Reply: Equatable, Sendable {
    case option(Int), words(String)

    static let action = "tb.reply"
    static let options = ["tb.option.0", "tb.option.1", "tb.option.2"]

    init?(action: String, words: String?) {
        if let place = Self.options.firstIndex(of: action) {
            self = .option(place)
        } else if action == Self.action, let words {
            self = .words(words)
        } else {
            return nil
        }
    }
}

extension Alert {
    /// Says an answer wasn't sent. It takes the first one's place: the same question can be answered from it, and the Mac
    /// can still take it back.
    init(_ first: Alert, unsent answer: String, to mac: String?, _ trouble: MacError) {
        self = first
        id = "\(first.pushed.mac).\(first.pushed.key)"
        title = "Answer not sent"
        let mac = mac ?? "the Mac", quoted = "“\(answer.count > 80 ? answer.prefix(79) + "…" : answer)”"
        var canRetry = true
        switch trouble {
        case let .unreachable(why): body = "\(quoted) didn’t reach \(mac). \(why.sentence)"
        case .lost, .cancelled, .unreadable:
            title = "Answer may not have arrived"
            body = "\(quoted) may not have reached \(mac). \(trouble == .cancelled ? "It took too long." : trouble == .lost ? "The connection was lost." : "Its reply couldn’t be read.")"
        case .locked: body = "\(quoted) didn’t reach \(mac). The iPhone was locked."
        case let .refused(refusal) where refusal.code == .alreadyHandled:
            canRetry = false
            body = refusal.text
        case _ where trouble.isUnpaired:
            canRetry = false
            body = "\(quoted) didn’t reach \(mac). This iPhone isn’t connected to it any more."
        case let .refused(refusal): body = "\(mac) didn’t take \(quoted). \(refusal.text)"
        case .faceCancelled, .faceUnavailable, .pairAgain: body = "\(quoted) didn’t reach \(mac)."
        }
        guard canRetry else {
            category = ""
            return
        }
        // The buttons are only numbers.
        for (place, option) in (pushed.ask?.options ?? []).enumerated() { body += "\n\(place + 1). \(option)" }
    }
}

private extension Unreachable {
    var sentence: String {
        switch self {
        case .away: "You’re away from its network."
        case .noPermission: "Local Network is off for Taskboard."
        case .notFound, .noAnswer: "It didn’t answer."
        }
    }
}

private extension MacError {
    var isUnpaired: Bool { if case let .refused(refusal) = self { refusal.code == .unpaired } else { self == .pairAgain } }
}
