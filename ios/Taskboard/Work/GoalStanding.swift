import Foundation

/// Where a goal is, in the order that matters to the owner: what it's stuck on, what goes on, what's next.
struct GoalStanding: Equatable {
    enum State { case failed, closed, needs, design, review, working, held, waiting, starting, paused, part, ready, scheduled, done }
    enum Group: CaseIterable { case stuck, running, ready, finished }

    let state: State
    /// What it waits for the owner with.
    var item: NeedsItem?

    /// `needs` is what waits on its Mac, or nil while that isn't known: then the goal's own counts have to do.
    init(_ goal: GoalRow, needs: [NeedsItem]?) {
        let mine = needs?.filter { ($0.goal?.ref ?? $0.ref) == goal.ref } ?? []
        func first(_ kinds: NeedsItem.Kind...) -> NeedsItem? { mine.first { kinds.contains($0.kind) } }
        // A failed task that its goal went on without isn't waiting for anybody.
        let failed = goal.failed > 0 && (needs == nil || goal.paused || first(.stage) != nil)
        let stuck = goal.stuck ?? ""

        if goal.state == .finished { state = .done } else
        if let one = first(.failed) { (state, item) = (.failed, one) } else
        if failed { (state, item) = (.failed, first(.stage)) } else
        if let one = first(.lost) { (state, item) = (.closed, one) } else
        if let one = first(.question, .todo) { (state, item) = (.needs, one) } else
        if let one = first(.design) { (state, item) = (.design, one) } else
        if let one = first(.stage) { (state, item) = (.review, one) } else
        if goal.needs > 0 { state = .needs } else
        if goal.paused { state = .paused } else
        if goal.active > 0 { state = .working } else
        if stuck.isAboutLimit { state = .held } else
        if goal.startAt != nil { state = .scheduled } else
        if goal.state == .ready { state = .ready } else
        if !stuck.isEmpty { state = .waiting } else
        if goal.queued > 0 { state = .starting } else { state = .part }
    }

    var group: Group {
        switch state {
        case .failed, .closed, .needs, .design, .review: .stuck
        case .working, .held, .waiting, .starting, .paused, .part: .running
        case .ready, .scheduled: .ready
        case .done: .finished
        }
    }

    func look(_ goal: GoalRow, _ clock: MacClock) -> Appearance {
        var look = switch state {
        case .failed: Appearance(word: "Failed", icon: .stop, tone: .failed)
        case .closed: Appearance(word: "Terminal closed", icon: .closed, tone: .failed)
        case .needs: Appearance(word: "Needs you", icon: .question, tone: .needs)
        case .design: Appearance(word: "Design ready", icon: .design, tone: .needs)
        case .review: Appearance(word: "Review stop", icon: .flag, tone: .goal)
        case .working: Appearance(word: "Working", icon: .work, tone: .working)
        case .held: Appearance(word: "Held", icon: .clock, tone: .idle)
        case .waiting: Appearance(word: "Waiting", icon: .hour, tone: .idle)
        case .starting: Appearance(word: "Starting", icon: .work, tone: .working)
        case .paused: Appearance(word: "Paused", icon: .pause, tone: .idle)
        case .part: Appearance(word: "Partly run", icon: .goals, tone: .idle)
        case .ready: Appearance(word: "Ready", icon: .goals, tone: .idle)
        case .scheduled: Appearance(word: "Starts \(goal.startAt.map(clock.words) ?? "later")", icon: .clock, tone: .idle)
        case .done: Appearance(word: "Done", icon: .tick, tone: .done)
        }
        if goal.paused, state != .paused, state != .done { look.word? += " · Paused" }
        return look
    }

    /// One line for a list.
    func line(_ goal: GoalRow) -> String? {
        switch state {
        case .failed, .closed, .needs, .design: item?.title ?? goal.stuck
        case .review: item?.text ?? goal.stuck
        case .held, .waiting: goal.stuck
        case .working: goal.now.first.map { $0.title + (goal.active > 1 ? ", and \(goal.active - 1) more" : "") } ?? Self.tasks(goal.active, "working")
        case .starting: Self.tasks(goal.queued, "in line")
        case .paused: goal.active > 0 ? "\(Self.tasks(goal.active, "working")). No new tasks start" : "No new tasks start"
        case .part: "The rest hasn’t been run"
        case .ready, .scheduled: Self.tasks(goal.total)
        case .done: nil
        }
    }

    /// What its own page says under its name.
    func sentence(_ goal: GoalRow, _ clock: MacClock) -> String? {
        switch state {
        case .failed, .closed, .needs: item.map(\.text) ?? goal.stuck
        case .design: item?.title ?? goal.stuck
        case .review: [item?.text ?? goal.stuck, goal.active > 0 ? Self.tasks(goal.active, "working") + "." : nil].compactMap(\.self).joined(separator: " ")
        case .held: "The usage limit is reached. Its tasks start when it resets."
        case .part: goal.startAt.map { "The rest starts at \(clock.words($0))." } ?? "The rest hasn’t been run."
        case .paused: goal.active > 0 ? "\(Self.tasks(goal.active, "working")). No new tasks start." : "No new tasks start."
        case .ready, .scheduled: goal.tldr
        case .working, .starting, .waiting: line(goal)
        case .done: nil
        }
    }

    static func tasks(_ count: Int, _ doing: String? = nil) -> String {
        "\(count) \(count == 1 ? "task" : "tasks")" + (doing.map { " \($0)" } ?? "")
    }
}

extension String {
    /// The Mac says why something waits in its own words, and only this one has a button of its own.
    var isAboutLimit: Bool { localizedCaseInsensitiveContains("usage limit") }
}

extension GoalStanding.Group {
    var title: String {
        switch self {
        case .stuck: "Stuck"
        case .running: "Running"
        case .ready: "Ready to start"
        case .finished: "Finished"
        }
    }
}
