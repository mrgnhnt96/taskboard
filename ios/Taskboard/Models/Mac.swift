import Foundation

struct Mac: Codable, Equatable, Sendable, Identifiable {
    struct Running: Codable, Equatable, Sendable {
        var goals: Int
        var tasks: Int
    }

    struct Hours: Codable, Equatable, Sendable {
        var on: Bool
        var open: Bool
        var span: String?
        /// `HH:MM` on the Mac's clock.
        var todayUntil: String?
        var nextOpen: String?
    }

    struct Usage: Codable, Equatable, Sendable, Identifiable {
        var key: String
        var label: String
        var pct: Double
        var resetsAt: Date?
        var id: String { key }
    }

    var id: String
    var name: String
    var version: String
    var localUrl: String?
    var awayUrl: String?
    var api: Int
    var minApi: Int
    var features: [String]
    var tz: String
    var running: Running
    var needs: Int
    var hours: Hours
    var usage: [Usage]
}

struct Alerts: Codable, Equatable, Sendable {
    var question: Bool
    var approve: Bool
    var broken: Bool
    var idle: Bool
    var finished: Bool
}

struct Push: Codable, Equatable, Sendable {
    enum State: String, OpenWord {
        case on, noToken = "no_token", refused
        /// The Mac has no push key set up.
        case off
        case unknown
    }

    var state: State
    var why: String?
}

/// What the Mac knows about this phone.
struct Me: Codable, Equatable, Sendable {
    struct Phone: Codable, Equatable, Sendable {
        var id: String
        var name: String
        var keyType: String
        var pairedAt: Date
    }

    var phone: Phone
    var alerts: Alerts
    var push: Push
}

struct Project: Row {
    var name: String
    var canRun: Bool
    var releases: Bool
    var id: String { name }
}
