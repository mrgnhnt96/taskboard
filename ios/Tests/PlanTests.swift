import Foundation
import Testing
@testable import Taskboard

@MainActor
struct PlanTests {
    /// 2:30 PM on the fixtures' Mac, whatever its time zone: its limits reset at 5 PM UTC.
    private let now = try! Date("2026-09-21T14:30:00Z", strategy: .iso8601)

    private func goal(_ changes: [String: Any] = [:]) throws -> Goal {
        let ready: [String: Any] = ["state": "ready", "done": 0, "active": 0, "needs": 0, "can": ["run"]]
        return try JSONDecoder.phone.decode(Goal.self, from: Fixtures.json(Fixtures.read("/phone/goals/3", ready.merging(changes) { $1 })))
    }

    private func plan(_ changes: [String: Any] = [:]) throws -> GoalPlan {
        try JSONDecoder.phone.decode(GoalPlan.self, from: Fixtures.json(Fixtures.read("/phone/goal-plans/6", changes)))
    }

    private func mac(_ change: (inout Mac) -> Void = { _ in }) throws -> Mac {
        var mac = try JSONDecoder.phone.decode(Mac.self, from: Fixtures.json(Fixtures.read("/phone/mac")))
        mac.tz = "UTC"
        mac.hours.on = false
        change(&mac)
        return mac
    }

    private func read(_ goal: Goal?, plan: GoalPlan? = nil, mac: Mac? = nil) throws -> PlanReading {
        PlanReading(plan: plan, goal: goal, mac: try mac ?? self.mac(), now: now)
    }

    // MARK: - What it says

    @Test func beforeItsAGoal() throws {
        let making = try read(nil, plan: plan(["state": "planning", "goal": NSNull()]))
        #expect(making.stage == .planning && making.buttons.map(\.act) == [.stopPlanning])
        #expect(try read(nil).buttons.isEmpty, "It isn't read yet")
        let stopped = try read(nil, plan: plan(["state": "failed", "goal": NSNull(), "run_dropped": NSNull()]))
        #expect(stopped.stage == .stopped && stopped.buttons.map(\.act) == [.changeWords, .planAgain] && !stopped.buttons[1].needsFace)
        #expect(try read(nil, plan: plan(["state": "failed", "goal": NSNull(), "run": true])).buttons[1].needsFace)
    }

    @Test func ready() throws {
        let one = try read(goal(), plan: plan())
        #expect(one.stage == .ready && one.look.word == "Plan ready" && one.dropped == "The plan check found a problem: two tasks change the same file at once.")
        #expect(one.buttons == [.init(label: "Run now", act: .run(.init()), isMain: true, needsFace: true)])
        #expect(try read(goal(["can": [String]()])).buttons.isEmpty)
    }

    @Test func itsCheck() throws {
        let checking = try goal(["plan_check": ["state": "running", "problems": [String]()]])
        #expect(try read(checking).stage == .checking && read(checking).buttons.count == 1)
        #expect(try read(checking, plan: plan(["run": true])).buttons.isEmpty, "It runs by itself")
        let found = try read(goal(["plan_check": ["state": "done", "problems": ["Two tasks change the same file at once"]]]))
        #expect(found.stage == .blocked && found.buttons.isEmpty)
        #expect(try read(goal(["plan_check": ["state": "done", "problems": [String]()]])).stage == .ready)
        #expect(try read(goal(["plan_check": ["state": "failed", "problems": [String]()]])).stage == .ready, "It couldn't be checked")
    }

    @Test func turningItDown() throws {
        let can = ["can": ["run", "drop"]] as [String: Any]
        #expect(try read(goal(can)).more == [.replan, .dropGoal])
        #expect(try read(goal()).more.isEmpty, "An older Mac can't")
        let found = try read(goal(["can": ["run", "drop"], "plan_check": ["state": "done", "problems": ["Two tasks change the same file at once"]]]))
        #expect(found.more == [.dropGoal] && found.buttons.map(\.act) == [.replan])
        #expect(try read(goal(["can": ["run", "drop"], "plan_check": ["state": "running", "problems": [String]()]])).more.isEmpty)
    }

    @Test func outsideWorkHours() throws {
        let shut = try mac { $0.hours = .init(on: true, open: false, nextOpen: "2026-09-22T09:00") }
        let one = try read(goal(), mac: shut)
        #expect(one.buttons.map(\.label) == ["Run at 9:00 AM", "Run now"])
        #expect(one.buttons.map(\.act) == [.run(.init(at: "2026-09-22T09:00")), .run(.init(now: true))])
        let held = try read(goal(["state": "running"]), mac: shut)
        #expect(held.stage == .held && held.look.word == "Runs at 9:00 AM" && held.buttons.map(\.act) == [.run(.init(now: true, pastLimit: true))])
        #expect(try read(goal(["state": "running", "active": 1]), mac: shut).stage == .running)
    }

    @Test func aLimitThatsNearlyUsed() throws {
        let resets = try Date("2026-09-21T16:59:20Z", strategy: .iso8601)
        let full = try mac { $0.usage = [.init(key: "five_hour", label: "5h", pct: 93.6, resetsAt: resets), .init(key: "seven_day", label: "7d", pct: 60, resetsAt: resets)] }
        let one = try read(goal(), mac: full)
        #expect(one.limit == .init(name: "5-hour", pct: 94, resets: "2026-09-21T17:00"))
        #expect(one.buttons.map(\.act) == [.run(.init(pastLimit: true)), .run(.init(at: "2026-09-21T17:00"))] && one.buttons[1].label.hasSuffix("5:00 PM"))
        #expect(try read(goal(), mac: mac { $0.usage = [.init(key: "five_hour", label: "5h", pct: 99, resetsAt: now)] }).limit == nil, "It's reset by now")
    }

    @Test func scheduledAndPast() throws {
        let later = try read(goal(["start_at": "2026-09-21T17:00", "can": ["run", "unschedule"]]))
        #expect(later.stage == .scheduled && later.look.word?.hasSuffix("5:00 PM") == true && later.buttons.map(\.act) == [.dontRun, .run(.init(pastLimit: true))])
        for changes in [["failed": 1], ["needs": 1], ["state": "finished"], ["paused": true]] as [[String: Any]] {
            let past = try read(goal(changes))
            #expect(past.stage == .past && past.buttons.isEmpty)
        }
    }

    // MARK: - What it does

    private func setup() async throws -> FrameSetup {
        let mac = StandInMac()
        mac.fill()
        return try await FrameSetup(mac)
    }

    private func model(_ what: PlanPlace.What, _ all: FrameSetup) async throws -> PlanModel {
        let place = PlanPlace(mac: all.store.id, what: what)
        all.frame.open(place, in: .goals)
        let model = PlanModel(place, on: all.store, in: all.frame)
        try await eventually("It was never read") { !model.isUnread }
        return model
    }

    @Test func aPlanBecomesItsGoal() async throws {
        let all = try await setup(), model = try await model(.plan(8), all)
        model.planChanged()
        #expect(model.reading.stage == .planning && model.steps == ["Reading the order code"])
        all.mac.says("/phone/goal-plans/8", Fixtures.read("/phone/goal-plans/6", ["id": 8]))
        await model.refresh()
        model.planChanged()
        #expect(model.steps.isEmpty && model.goal != nil)
        try await eventually { model.reading.stage == .ready && model.tasks(in: 2).count == 2 }
        #expect(model.tasks(in: 1).map(\.ref) == ["T40"])
    }

    @Test func aPlanWithoutWavesHasItsTasks() async throws {
        let all = try await setup()
        let waves = try await model(.goal("G9"), all)
        try await eventually { waves.tasks(in: 2).count == 2 }
        let loose = waves.tasks(outside: try #require(waves.goal?.value).waves)
        #expect(loose.isEmpty)
        let row = (Fixtures.read("/phone/tasks")["items"] as! [[String: Any]])[1]
        all.mac.says("/phone/goals/9", Fixtures.read("/phone/goals/3", ["ref": "G9", "state": "ready", "waves": [Any]()]))
        all.mac.says("/phone/tasks?goal=G9", Fixtures.list(["T40", "T41"].map { row.merging(["ref": $0, "wave": NSNull(), "goal": ["ref": "G9", "name": "Dark theme"]]) { $1 } }))
        let small = try await model(.goal("G9"), all)
        try await eventually { small.goal?.value?.waves.isEmpty == true && small.tasks(outside: []).map(\.ref) == ["T40", "T41"] }
    }

    @Test func running() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        await model.act(.run(.init(now: true, pastLimit: true)))
        #expect(model.failure == nil && all.mac.asked("POST", "/goals/9/run").map(\.face) == [true])
        #expect(try all.sent("/goals/9/run").value(forKey: "past_limit") as? Bool == true)
        all.mac.set { $0.refuses[Target.base + "/goals/9/run"] = "conflict" }
        await model.act(.run(.init()))
        #expect(model.failure?.words == "Not run. It's already running." && model.failure?.again == "Run again" && model.busy == nil)
    }

    @Test func stoppingAPlanGivesItsWordsBack() async throws {
        let all = try await setup(), model = try await model(.plan(8), all)
        await model.act(.stopPlanning)
        let form = try #require(all.frame.composing)
        #expect(all.mac.asked("POST", "/phone/goal-plans/8/drop").count == 1 && all.frame.isAtRoot)
        #expect(form.thing == .goal && form.text(.words).hasPrefix("Email people") && form.draft.retries == nil)
    }

    @Test func droppingTheGoalCanBeUndone() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        await model.act(.dropGoal)
        #expect(all.mac.asked("POST", "/phone/goals/9/drop").count == 1 && all.frame.isAtRoot && all.frame.composing == nil)
        let undo = try #require(all.frame.undos.last)
        #expect(undo.text == "“Dark theme” dropped" && undo.verb == "Undo")
        undo.undo?()
        try await eventually { !all.frame.isAtRoot }
        #expect(all.mac.asked("POST", "/phone/goals/9/restore").count == 1)
    }

    @Test func undoingTheDropCanFail() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        await model.act(.dropGoal)
        all.mac.set { $0.refuses[Target.base + "/phone/goals/9/restore"] = "conflict" }
        let undo = try #require(all.frame.undos.last)
        all.frame.drop(undo)
        undo.undo?()
        try await eventually { all.frame.undos.last?.verb == "Try again" }
        #expect(all.frame.undos.last?.text.hasPrefix("Not brought back.") == true && all.frame.isAtRoot)
    }

    @Test func planningItAgainStartsFromItsWords() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        await model.act(.replan)
        let form = try #require(all.frame.composing)
        #expect(all.mac.asked("POST", "/phone/goals/9/drop").count == 1 && all.frame.isAtRoot && all.frame.undos.isEmpty)
        #expect(form.thing == .goal && form.text(.words) == "Follow the phone's light or dark look." && form.draft.project == "webapp" && form.draft.retries == nil)
    }

    @Test func aDropWhoseAnswerIsLostIsAskedAgain() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        all.mac.set { $0.losesAnswers = true }
        await model.act(.replan)
        #expect(model.failure?.act == .replan && !all.frame.isAtRoot)
        all.mac.set {
            $0.losesAnswers = false
            $0.refuses[Target.base + "/phone/goals/9"] = "not_found"
        }
        await model.refresh()
        #expect(model.isGone && model.failure != nil, "The goal is gone, and its words aren't back yet")
        await model.act(.replan)
        let bodies = all.mac.asked("POST", "/phone/goals/9/drop").map(\.body)
        #expect(bodies.count == 2 && bodies[0] != nil && bodies[0] == bodies[1], "The same request, which the Mac does once")
        #expect(all.frame.isAtRoot && all.frame.composing?.text(.words) == "Follow the phone's light or dark look.")
    }

    @Test func aGoalThatCantBeDropped() async throws {
        let all = try await setup(), model = try await model(.goal("G9"), all)
        all.mac.set { $0.refuses[Target.base + "/phone/goals/9/drop"] = "conflict" }
        await model.act(.dropGoal)
        #expect(model.failure?.words.hasPrefix("Not dropped.") == true && model.failure?.act == .dropGoal && !all.frame.isAtRoot)
    }

    @Test func aFailedPlan() async throws {
        let all = try await setup(), model = try await model(.plan(7), all)
        await model.act(.changeWords)
        let form = try #require(all.frame.composing)
        #expect(form.draft.retries == 7 && form.draft.run && !all.frame.isAtRoot, "Its page stays under the form")
        try await eventually { form.home != nil }
        form.type("Email people when it ships", in: .words)
        await form.send()
        #expect(form.failure == nil && all.frame.paths[.goals]?.count == 1, "It's the page that was open already")
        #expect(try all.sent("/phone/goal-plans/7/retry").value(forKey: "words") as? String == "Email people when it ships")
        await model.act(.planAgain)
        #expect(all.mac.asked("POST", "/phone/goal-plans/7/retry").count == 2)
    }

    @Test func aPlanThatsGone() async throws {
        let all = try await setup(), model = PlanModel(.init(mac: all.store.id, what: .goal("G99")), on: all.store, in: all.frame)
        try await eventually { model.isGone }
        #expect(model.isUnread)
    }
}
