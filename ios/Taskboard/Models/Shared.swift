import Foundation

/// A set of words the Mac may add to. One this app doesn't know reads as `unknown`, never as a failure.
protocol OpenWord: RawRepresentable<String>, Codable, Hashable, Sendable {
    static var unknown: Self { get }
}

extension OpenWord {
    init(from decoder: any Decoder) throws {
        self = Self(rawValue: try decoder.singleValueContainer().decode(String.self)) ?? .unknown
    }
}

/// A row together with the rest of what its own page shows. The Mac sends both as one object.
@dynamicMemberLookup
struct Whole<Front: Decodable & Equatable & Sendable, Rest: Decodable & Equatable & Sendable>: Decodable, Equatable, Sendable {
    var row: Front
    var rest: Rest

    init(from decoder: any Decoder) throws {
        row = try Front(from: decoder)
        rest = try Rest(from: decoder)
    }

    subscript<Value>(dynamicMember path: KeyPath<Front, Value>) -> Value { row[keyPath: path] }
    subscript<Value>(dynamicMember path: KeyPath<Rest, Value>) -> Value { rest[keyPath: path] }
}

/// One page of a list.
struct Paged<Item: Codable & Sendable>: Codable, Sendable {
    var items: [Item]
    var total: Int
    /// What to ask for the next page with. Nil on the last one.
    var next: String?
}

struct GoalLink: Codable, Hashable, Sendable {
    var ref: String
    var name: String
}

/// More of a text that was cut short.
struct MoreText: Codable, Equatable, Sendable {
    var text: String
    var next: Int?
}

/// A row in a list the event stream keeps up to date.
protocol Row: Codable, Equatable, Sendable, Identifiable where ID: Sendable {}

/// What a goal, task or thing that needs the owner lets the phone do.
enum Can: String, OpenWord {
    case answer, answerLater = "answer_later", pick, pickWords = "pick_words", pickLater = "pick_later", takeBack = "take_back", approve, changes, done, notNeeded = "not_needed", cantDo = "cant_do", waiting
    case `continue`, resume, tryAgain = "try_again", run, runAt = "run_at", start, startAt = "start_at", unschedule
    case pause, unpause, restart, stop, putOff = "put_off", bringBack = "bring_back", drop
    case unknown
}
