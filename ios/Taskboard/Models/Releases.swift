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
        var line: String?
        var channel: String?
        var version: String?
        var runUrl: String?
        var pageUrl: String?
    }

    /// The release that's set to be cut once its work is done.
    struct Pending: Codable, Equatable, Sendable {
        struct After: Codable, Equatable, Sendable {
            var ref: String
            var state: String
            var why: String?
            var title: String?
        }

        var project: String
        var name: String
        var notes: String?
        var after: [After]
        var now: Bool?
        var running: Bool?
    }

    struct Dropped: Codable, Equatable, Sendable {
        var name: String
        var why: String?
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
