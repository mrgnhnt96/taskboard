import Foundation
import Observation

/// Where a plan's page is: a plan Claude is making, or the goal it became.
struct PlanPlace: Hashable {
    enum What: Hashable { case plan(Int), goal(String) }
    var mac: String
    var what: What
}

/// One plan from its first step to the goal it becomes, and what the owner does with it.
@MainActor @Observable
final class PlanModel {
    struct Failure: Equatable {
        var words: String
        var again: String
        var act: PlanAct
    }

    let mac: MacStore
    let place: PlanPlace
    private(set) var plan: Page<GoalPlan>?
    private(set) var goal: Page<Goal>?
    private(set) var tasks: Listing<TaskRow>?
    /// What Claude has done so far, the last of it now. Only what was seen while this was open.
    private(set) var steps: [String] = []
    /// What's being done now. Nothing else can be until it's over.
    private(set) var busy: PlanAct?
    private(set) var failure: Failure?
    /// Claude's limit will hold the goal that was just run.
    private(set) var hint: String?

    @ObservationIgnored private weak var frame: Frame?
    /// The Mac's answer to this got lost. The same again can't do it twice.
    @ObservationIgnored private var kept: (act: PlanAct, send: Attempt)?

    private typealias Attempt = @MainActor () async throws(MacError) -> String?

    init(_ place: PlanPlace, on mac: MacStore, in frame: Frame) {
        self.place = place
        self.mac = mac
        self.frame = frame
        switch place.what {
        case let .plan(id): plan = mac.goalPlan(id)
        case let .goal(ref): read(ref)
        }
        planChanged()
    }

    var reading: PlanReading { PlanReading(plan: plan?.value, goal: goal?.value, mac: mac.mac) }
    /// Nothing can be said of it yet.
    var isUnread: Bool { goal?.value == nil && (goal != nil || plan?.value == nil) }
    /// The Mac doesn't have it any more.
    var isGone: Bool {
        guard isUnread, case let .refused(refusal) = goal == nil ? plan?.trouble : goal?.trouble else { return false }
        return refusal.status == 404
    }

    /// The plan is read again as it goes: it takes another step, and then it's a goal.
    func planChanged() {
        guard let now = plan?.value else { return }
        if now.state == .planning {
            if let step = now.step, step != steps.last { steps.append(step) }
        } else {
            steps = []
        }
        if goal == nil, let ref = now.goal { read(ref) }
    }

    private func read(_ ref: String) {
        goal = mac.goal(ref)
        tasks = mac.tasks(goal: ref)
    }

    func refresh() async {
        await plan?.refresh()
        await goal?.refresh()
        await tasks?.refresh()
    }

    func tasks(in wave: Int) -> [TaskRow] { tasks?.rows.filter { $0.wave == wave } ?? [] }
    /// Tasks nobody put in a wave. A small plan has no waves, and all its tasks are these.
    func tasks(outside waves: [GoalRest.Wave]) -> [TaskRow] { tasks?.rows.filter { task in !waves.contains { $0.wave == task.wave } } ?? [] }

    // MARK: - Doing

    func act(_ act: PlanAct) async {
        guard busy == nil else { return }
        if act == .changeWords { return write(retrying: true) }
        busy = act
        failure = nil
        hint = nil
        defer { busy = nil }
        let send = if let kept, kept.act == act { kept.send } else { attempt(act) }
        do throws(MacError) {
            hint = try await send()
            kept = nil
            Haptic.sent.play()
            if act == .stopPlanning {
                write(retrying: false)
            } else {
                // The buttons wait for what the Mac makes of it.
                await plan?.refresh()
                await goal?.refresh()
            }
        } catch {
            kept = error == .lost ? (act, send) : nil
            guard let why = error.words(on: mac.name) else { return }
            let (what, again) = switch act {
            case .run: ("Not run.", "Run again")
            case .dontRun: ("It still runs.", "Try again")
            case .stopPlanning: ("Not stopped.", "Try again")
            case .planAgain, .changeWords: ("Not planned.", "Plan again")
            }
            failure = Failure(words: "\(what) \(why)", again: again, act: act)
            Haptic.refused.play()
        }
    }

    private func attempt(_ act: PlanAct) -> Attempt {
        let mac = mac, plan = plan?.value, ref = goal?.value?.ref ?? ""
        switch act {
        case .stopPlanning: return done(.dropPlan(plan?.id ?? 0))
        case .planAgain:
            let action = Action<Planned>.retryPlan(plan?.id ?? 0, run: plan?.wantedRun ?? false)
            return { () async throws(MacError) in
                _ = try await mac.perform(action)
                return nil
            }
        case let .run(run):
            let action = Action<Started>.run(ref, now: run.now, at: run.at.map(StartAt.at) ?? .soon, pastLimit: run.pastLimit)
            return { () async throws(MacError) in try await mac.perform(action).limitHint }
        case .dontRun:
            let action = Action<Started>.unscheduleGoal(ref)
            return { () async throws(MacError) in
                _ = try await mac.perform(action)
                return nil
            }
        case .changeWords: return { () async throws(MacError) in nil }
        }
    }

    private func done(_ action: Action<Done>) -> Attempt {
        let mac = mac
        return { () async throws(MacError) in
            _ = try await mac.perform(action)
            return nil
        }
    }

    /// Back to the words. A plan that failed is tried again with them; one that was stopped is gone, and its page with it.
    private func write(retrying: Bool) {
        guard let plan = plan?.value, let frame else { return }
        let draft = Draft(words: plan.words, mac: mac.id, project: plan.project, run: plan.wantedRun, retries: retrying ? plan.id : nil)
        if !retrying { frame.pop() }
        frame.write(Composer.Bringing(thing: .goal, draft: draft), over: retrying ? place : nil)
    }
}
