import Foundation

struct GoalRow: Row {
    enum State: String, OpenWord { case ready, running, finished, unknown }

    struct Now: Codable, Equatable, Sendable {
        var ref: String
        var title: String
        var status: TaskRow.Status
    }

    var ref: String
    var name: String
    var project: String
    var tldr: String?
    var state: State
    var paused: Bool
    /// `YYYY-MM-DDTHH:MM` on the Mac's clock.
    var startAt: String?
    var total: Int
    var done: Int
    var active: Int
    var queued: Int
    var needs: Int
    var failed: Int
    var now: [Now]
    var stuck: String?
    var finishedAt: Date?
    var updatedAt: Date
    var id: String { ref }
}

struct GoalRest: Codable, Equatable, Sendable {
    struct Wave: Codable, Equatable, Sendable, Identifiable {
        var wave: Int
        var name: String?
        var state: String
        var total: Int
        var done: Int
        var failed: Int
        var stopAfter: Bool
        var id: Int { wave }
    }

    struct PlanCheck: Codable, Equatable, Sendable {
        var state: String
        var problems: [String]
    }

    var outcome: String?
    var result: String?
    var waves: [Wave]
    var planCheck: PlanCheck?
    var attachments: Int
    var needsKey: String?
    var can: [Can]
    var faceId: [Can]
    var cut: [String]
}

typealias Goal = Whole<GoalRow, GoalRest>

/// A goal Claude is planning from the owner's words.
struct GoalPlan: Row {
    enum State: String, OpenWord { case planning, failed, planned, unknown }

    var id: Int
    var words: String
    var project: String
    var createdAt: Date
    var state: State
    var step: String?
    var error: String?
    var goal: String?
    var run: Bool
    var runDropped: String?
    var cut: [String]
}

struct TaskRow: Row {
    enum Kind: String, OpenWord { case agent, design, research, brainstorm, human, unknown }
    enum Status: String, OpenWord { case planned, queued, working, needs, done, unknown }

    struct PR: Codable, Equatable, Sendable {
        var num: Int
        var checks: String?
        var review: String?
    }

    var ref: String
    var title: String
    var project: String
    var goal: GoalLink?
    var wave: Int?
    var kind: Kind
    var status: Status
    var failed: Bool
    var lost: Bool
    var starting: Bool
    /// The owner closed its terminal. A Mac from before phones could tell says nothing.
    var stopped: Bool?
    var latest: String?
    var waiting: String?
    var startAt: String?
    var pr: PR?
    var updatedAt: Date
    var id: String { ref }
}

struct TaskRest: Codable, Equatable, Sendable {
    /// The rest of the row's pull request.
    struct PR: Codable, Equatable, Sendable {
        var url: String?
        var title: String?
        var label: String?
        var failing: [String]
    }

    enum CodingKeys: String, CodingKey {
        case detail, result, startedAt, finishedAt, attachments, needsKey, can, faceId, cut
        case pull = "pr"
    }

    var detail: String?
    var result: String?
    var startedAt: Date?
    var finishedAt: Date?
    var pull: PR?
    var attachments: Int
    var needsKey: String?
    var can: [Can]
    var faceId: [Can]
    var cut: [String]
}

/// A task on the board. `BoardTask` because `Task` is Swift's own.
typealias BoardTask = Whole<TaskRow, TaskRest>

struct HistoryEntry: Row {
    var id: Int
    var at: Date
    var who: String
    var text: String
}

struct Attachment: Row {
    var id: Int
    var kind: String
    var title: String
    var at: Date
    var ref: String?
    var url: String?
    /// The path of its file on the Mac.
    var file: String?
}

/// A hit from the Mac's search.
struct Hits: Codable, Equatable, Sendable {
    struct Hit: Codable, Equatable, Sendable {
        var kind: String
        var id: Int
        var ref: String?
        var title: String
        var state: String?
        var project: String?
        var goal: GoalLink?
        var issueKind: IssueRow.Kind?
        var score: Double
    }

    var project: String?
    var hits: [Hit]
}
