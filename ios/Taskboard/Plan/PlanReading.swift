import Foundation

/// Something the owner can do with a plan.
enum PlanAct: Equatable {
    case stopPlanning, changeWords, planAgain
    case run(Run)
    case dontRun
    /// Drop the goal and start over from its words.
    case replan
    case dropGoal

    struct Run: Equatable {
        /// Although it's outside work hours.
        var now: Bool?
        /// At this minute on the Mac's clock.
        var at: String?
        /// Although Claude's limit is nearly used.
        var pastLimit: Bool?
    }
}

/// A goal's plan as its page shows it, out of what the Mac says of the plan, the goal it became, and its own hours and limits.
struct PlanReading: Equatable {
    enum Stage: Equatable {
        case planning, stopped, checking, ready, blocked, scheduled, held, running
        /// Work on the goal is further than its plan.
        case past
    }

    struct Button: Equatable {
        var label: String
        var act: PlanAct
        var isMain = false
        /// It asks for Face ID.
        var needsFace = false
    }

    struct Limit: Equatable {
        var name: String
        var pct: Int
        /// When it's used again from nothing, on the Mac's clock.
        var resets: String

        var words: String { "Claude’s \(name) limit is \(pct)% used. It resets \(Hours.next(resets) ?? "later")." }
    }

    var stage: Stage
    var look: Appearance
    var buttons: [Button] = []
    /// What's behind its ··· button.
    var more: [PlanAct] = []
    var limit: Limit?
    /// Why a goal that was to run at once didn't.
    var dropped: String?

    /// A limit this full may stop a goal halfway.
    static let nearlyUsed = 90.0

    init(plan: GoalPlan?, goal: Goal?, mac: Mac?, now: Date = .now) {
        guard let goal else {
            if plan?.state == .failed {
                stage = .stopped
                look = Appearance(word: "Planning stopped", icon: .stop, tone: .failed)
                buttons = [
                    Button(label: "Change the words", act: .changeWords),
                    Button(label: "Plan again", act: .planAgain, isMain: true, needsFace: plan?.wantedRun == true),
                ]
            } else {
                stage = .planning
                look = Appearance(word: "Planning", icon: .clock, tone: .working)
                if plan?.state == .planning { buttons = [Button(label: "Stop planning", act: .stopPlanning)] }
            }
            return
        }
        let row = goal.row, canRun = goal.can.contains(.run), canDrop = goal.can.contains(.drop), clock = Calendar.on(mac)
        func when(_ minute: String?) -> String? { minute.flatMap { Hours.next($0, now: now, calendar: clock) } }
        // Outside work hours the board holds a run until they start, unless it's told not to.
        let isShut = mac.map { $0.hours.on && !$0.hours.open } ?? false, anyway: Bool? = isShut ? true : nil
        let runNow = Button(label: "Run now", act: .run(.init(now: anyway)), isMain: true, needsFace: true)

        if row.failed > 0 || row.needs > 0 || row.state == .finished || row.paused {
            stage = .past
            look = GoalStanding(row, needs: nil).look(row, MacClock(zone: mac?.tz, now: now))
        } else if let start = when(row.startAt) {
            stage = .scheduled
            look = Appearance(word: "Runs \(start)", icon: .clock, tone: .idle)
            if goal.can.contains(.unschedule) { buttons.append(Button(label: "Don’t run it", act: .dontRun)) }
            if canRun { buttons.append(Button(label: runNow.label, act: .run(.init(now: anyway, pastLimit: true)), isMain: true, needsFace: true)) }
        } else if row.state == .running {
            let isWaiting = isShut && row.active == 0 && row.done == 0
            stage = isWaiting ? .held : .running
            look = isWaiting
                ? Appearance(word: when(mac?.hours.nextOpen).map { "Runs \($0)" } ?? "Waits for work hours", icon: .clock, tone: .idle)
                : Appearance(word: "Running", icon: .goals, tone: .working)
            if isWaiting, canRun { buttons = [Button(label: "Run it anyway", act: .run(.init(now: true, pastLimit: true)), needsFace: true)] }
        } else if goal.planCheck?.problems.isEmpty == false {
            // The check is "done" when it found problems, and "failed" when it couldn't be made.
            stage = .blocked
            look = Appearance(word: "Can’t run yet", icon: .stop, tone: .failed)
            if canDrop {
                buttons = [Button(label: "Change the words", act: .replan)]
                more = [.dropGoal]
            }
        } else {
            let isChecking = goal.planCheck?.state == "running"
            stage = isChecking ? .checking : .ready
            look = isChecking ? Appearance(word: "Checking the plan", icon: .clock, tone: .working) : Appearance(word: "Plan ready", icon: .goals, tone: .needs)
            dropped = plan?.runDropped
            if canDrop, !isChecking { more = [.replan, .dropGoal] }
            // It runs by itself once the check is through.
            guard canRun, !(isChecking && plan?.run == true) else { return }
            limit = mac.flatMap { Limit($0, now: now, clock: clock) }
            if let limit, let resets = when(limit.resets) {
                buttons = [
                    Button(label: "Run it anyway", act: .run(.init(now: anyway, pastLimit: true)), needsFace: true),
                    Button(label: "Run \(resets)", act: .run(.init(at: limit.resets)), isMain: true, needsFace: true),
                ]
            } else {
                if isShut, let open = mac?.hours.nextOpen, let start = when(open) {
                    buttons.append(Button(label: "Run \(start)", act: .run(.init(at: open)), needsFace: true))
                }
                buttons.append(runNow)
            }
        }
    }
}

private extension PlanReading.Limit {
    /// The nearly used limit that takes longest to reset.
    init?(_ mac: Mac, now: Date, clock: Calendar) {
        let full = mac.usage.filter { $0.pct >= PlanReading.nearlyUsed && ($0.resetsAt ?? .distantPast) > now }
        guard let one = full.max(by: { $0.resetsAt! < $1.resetsAt! }), let resets = one.resetsAt else { return nil }
        let names = ["five_hour": "5-hour", "seven_day": "weekly"]
        self.init(name: names[one.key] ?? one.label, pct: min(100, Int(one.pct.rounded())), resets: clock.minute(after: resets))
    }
}

extension GoalPlan {
    /// The owner asked for it to run at once, whatever became of that.
    var wantedRun: Bool { run || runDropped != nil }
}

extension Calendar {
    /// The clock on a Mac's own menu bar.
    static func on(_ mac: Mac?) -> Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = mac.flatMap { TimeZone(identifier: $0.tz) } ?? .current
        return calendar
    }

    /// The first whole minute that isn't before a moment, as the board writes it: `2026-12-21T23:20`.
    func minute(after date: Date) -> String {
        let up = Date(timeIntervalSinceReferenceDate: (date.timeIntervalSinceReferenceDate / 60).rounded(.up) * 60)
        let part = dateComponents([.year, .month, .day, .hour, .minute], from: up)
        return String(format: "%04d-%02d-%02dT%02d:%02d", part.year!, part.month!, part.day!, part.hour!, part.minute!)
    }
}
