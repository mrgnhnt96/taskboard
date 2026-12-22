import Foundation

/// Where a task is, in the order that matters to the owner.
enum TaskStanding: Equatable {
    case done, failed, closed, needs, design, working, starting, stopped, held, scheduled, queued, planned
    /// It comes after work that isn't done, so there's nothing to press yet.
    case after

    /// `isAfter` is whether an earlier wave of its goal still has work.
    init(_ task: TaskRow, isAfter: Bool = false) {
        self = switch task.status {
        case .done: task.failed ? .failed : .done
        case _ where task.lost: .closed
        case _ where task.failed: .failed
        case .needs: task.kind == .design ? .design : .needs
        case .working: .working
        case .queued where task.starting: .starting
        case .planned, .queued, .unknown:
            if task.stopped == true { .stopped } else
            if task.waiting?.isAboutLimit == true { .held } else
            if task.startAt != nil { .scheduled } else
            if isAfter { .after } else
            if task.status == .queued { .queued } else { .planned }
        }
    }

    /// An agent has its terminal, so there's something to stop.
    var isLive: Bool { [.working, .starting, .needs, .design].contains(self) }

    func look(_ task: TaskRow, _ clock: MacClock) -> Appearance {
        switch self {
        case .done: Appearance(word: "Done", icon: .tick, tone: .done)
        case .failed: Appearance(word: "Failed", icon: .stop, tone: .failed)
        case .closed: Appearance(word: "Terminal closed", icon: .closed, tone: .failed)
        case .needs: Appearance(word: "Needs you", icon: .question, tone: .needs)
        case .design: Appearance(word: "Design ready", icon: .design, tone: .needs)
        case .working: Appearance(word: "Working", icon: .work, tone: .working)
        case .starting: Appearance(word: "Starting", icon: .work, tone: .working)
        case .stopped: Appearance(word: "Stopped", icon: .pause, tone: .idle)
        case .held: Appearance(word: "Held", icon: .clock, tone: .idle)
        case .scheduled: Appearance(word: "Starts \(task.startAt.map(clock.words) ?? "later")", icon: .clock, tone: .idle)
        case .queued: Appearance(word: "Queued", icon: .hour, tone: .idle)
        case .planned, .after: Appearance(word: "Planned", icon: .ring, tone: .idle)
        }
    }

    /// What's known of it beyond its state.
    func line(_ task: TaskRow) -> String? {
        switch self {
        case .done, .scheduled, .planned, .after: nil
        case .held: "The usage limit is reached. It starts when the limit resets."
        case .stopped: "Its agent stopped partway."
        case .queued: task.waiting ?? "Next when an agent is free"
        default: task.latest
        }
    }
}

/// A button on a goal's, a task's or a backlog item's page.
struct WorkButton: Identifiable {
    let title: String
    var isMain = false
    var face = false
    /// It works without the Mac: it only opens something.
    var opens = false
    let press: @MainActor () -> Void
    var id: String { title }
}
