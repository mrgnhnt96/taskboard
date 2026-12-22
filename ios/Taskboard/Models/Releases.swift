import Foundation

struct Release: Codable, Equatable, Sendable {
    enum State: String, OpenWord { case unreleased, building, out, failed, unknown }

    var ref: String
    var project: String
    var name: String?
    var notes: String?
    var tasks: Int
    var state: State
    var cutAt: Date?
    var failedAt: Date?
    var failedReason: String?
    var runUrl: String?
    var pageUrl: String?
    var cut: [String]
}

/// A task or pull request that went into a release.
struct ReleaseWork: Row {
    var ref: String
    var title: String
    var goal: String?
    var pr: Int?
    var id: String { ref }
}

/// A project's releases. With releases off, only `on` is there.
struct Releases: Codable, Equatable, Sendable {
    struct Made: Codable, Equatable, Sendable, Identifiable {
        var id: Int
        var ref: String
        var project: String
        var name: String
        var notes: String?
        var cutAt: Date?
        var failedAt: Date?
        var failedReason: String?
        var tasks: Int
        /// Whether its build came out. Nil when the board can't see one.
        var shipped: Bool?
        /// The board is still finding its build.
        var runLooking: Bool?
        var line: String?
        var channel: String?
        var version: String?
        var runUrl: String?
        var pageUrl: String?
    }

    /// The release that's being cut, or will be once its work is done.
    struct Pending: Codable, Equatable, Sendable {
        struct After: Codable, Equatable, Sendable {
            var ref: String
            var state: String
            var why: String?
            var title: String?
            /// How far a goal is.
            var done: Int?
            var total: Int?
        }

        var project: String
        var name: String
        var notes: String?
        var after: [After]
        var now: Bool?
        var running: Bool?
        var runningAt: Date?
        /// The last lines its script said, out of `logLines`.
        var log: [String]?
        var logLines: Int?
    }

    struct Dropped: Codable, Equatable, Sendable {
        var name: String
        var why: String?
        var at: Date?
        var next: String?
    }

    var project: String?
    var on: Bool
    var unreleased: Int?
    var releases: [Made]?
    var total: Int?
    var pending: Pending?
    var dropped: Dropped?
    var more: Bool?
}
