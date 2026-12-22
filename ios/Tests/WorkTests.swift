import Foundation
import Testing
@testable import Taskboard

extension Fixtures {
    static func read<Value: Decodable>(_ target: String) throws -> Value {
        try JSONDecoder.phone.decode(Value.self, from: #require(reads.first { $0.target == Target.base + target }).answer)
    }

    static var goal: GoalRow { get throws { try (read("/phone/goals/3") as Goal).row } }
    static var task: TaskRow { get throws { try (read("/phone/tasks/11") as BoardTask).row } }

    /// What waits for the owner, as it would for the first goal.
    static func need(_ kind: NeedsItem.Kind, _ text: String = "Why?") throws -> NeedsItem {
        var item = try #require((read("/phone/needs") as Paged<NeedsItem>).items.first)
        (item.kind, item.ref, item.goal, item.text) = (kind, "T12", GoalLink(ref: "G3", name: "Gift cards"), text)
        if kind == .stage { (item.ref, item.goal) = ("G3", nil) }
        return item
    }
}

extension MacClock {
    /// Monday Dec 21, 2026 at 9:30 PM in Denver.
    static let monday = MacClock(zone: "America/Denver", now: try! Date("2026-12-22T04:30:00Z", strategy: .iso8601))
}

@MainActor
struct WorkTests {
    private let clock = MacClock.monday

    // MARK: - Goals

    /// The goal as the fixtures have it, with nobody at work on it.
    private func goal(_ change: (inout GoalRow) -> Void = { _ in }) throws -> GoalRow {
        var goal = try Fixtures.goal
        (goal.active, goal.needs, goal.now) = (0, 0, [])
        change(&goal)
        return goal
    }

    @Test func whereAGoalIs() throws {
        func state(_ needs: [NeedsItem] = [], _ change: (inout GoalRow) -> Void = { _ in }) throws -> GoalStanding.State {
            GoalStanding(try goal(change), needs: needs).state
        }
        #expect(try state { $0.state = .finished } == .done)
        #expect(try state([Fixtures.need(.failed)]) { $0.failed = 1 } == .failed)
        #expect(try state([Fixtures.need(.lost), Fixtures.need(.question)]) == .closed)
        #expect(try state([Fixtures.need(.question), Fixtures.need(.stage)]) == .needs)
        #expect(try state([Fixtures.need(.todo)]) == .needs)
        #expect(try state([Fixtures.need(.design)]) == .design)
        #expect(try state([Fixtures.need(.stage)]) { $0.active = 1 } == .review)
        #expect(try state { ($0.paused, $0.active) = (true, 1) } == .paused)
        #expect(try state { ($0.active, $0.stuck) = (1, "Stage 2 waits.") } == .working)
        #expect(try state { $0.stuck = "Waits for the usage limit to reset." } == .held)
        #expect(try state { ($0.state, $0.startAt) = (.ready, "2026-12-21T23:00") } == .scheduled)
        #expect(try state { $0.state = .ready } == .ready)
        #expect(try state { $0.stuck = "Waits for another goal." } == .waiting)
        #expect(try state { $0.queued = 2 } == .starting)
        #expect(try state() == .part)
    }

    /// Another goal's questions say nothing of this one.
    @Test func onlyItsOwnQuestions() throws {
        var item = try Fixtures.need(.question)
        item.goal?.ref = "G4"
        #expect(try GoalStanding(goal(), needs: [item]).state == .part)
    }

    /// A goal that went on without its failed task isn't stuck. Until what waits is known, it's taken to be.
    @Test func aFailureThatWasPassed() throws {
        let one = try goal { ($0.failed, $0.active) = (1, 1) }
        #expect(GoalStanding(one, needs: []).state == .working)
        #expect(GoalStanding(one, needs: nil).state == .failed)
        #expect(try GoalStanding(one, needs: [Fixtures.need(.stage)]).state == .failed)
        #expect(GoalStanding(try goal { ($0.failed, $0.paused) = (1, true) }, needs: []).state == .failed)
    }

    @Test func whatAGoalSays() throws {
        let running = try goal { ($0.active, $0.now) = (3, [.init(ref: "T15", title: "Take a card", status: .working)]) }
        #expect(GoalStanding(running, needs: []).line(running) == "Take a card, and 2 more")
        let paused = try goal { ($0.active, $0.paused) = (1, true) }
        #expect(GoalStanding(paused, needs: []).line(paused) == "1 task working. No new tasks start")
        let asks = GoalStanding(paused, needs: [try Fixtures.need(.question, "Which one?")])
        #expect(asks.sentence(paused, clock) == "Which one?" && asks.look(paused, clock).word == "Needs you · Paused")
        let later = try goal { ($0.state, $0.startAt) = (.ready, "2026-12-22T08:00") }
        #expect(GoalStanding(later, needs: []).look(later, clock).word == "Starts 8:00 AM tomorrow")
        #expect(GoalStanding(later, needs: []).group == .ready)
    }

    @Test func whatStoppingAGoalDoes() throws {
        func text(_ needs: [NeedsItem] = [], _ change: (inout GoalRow) -> Void) throws -> String {
            let goal = try goal(change)
            return StopSheet.text(goal, GoalStanding(goal, needs: needs), clock)
        }
        #expect(try text { $0.active = 1 } == "One agent stops partway and the goal pauses. Resume picks them up again.")
        #expect(try text([Fixtures.need(.stage)]) { ($0.active, $0.needs) = (2, 1) } == "2 agents stop partway and the goal pauses. Continue picks them up again.")
    }

    // MARK: - Tasks

    @Test func whereATaskIs() throws {
        func standing(_ status: TaskRow.Status, after: Bool = false, _ change: (inout TaskRow) -> Void = { _ in }) throws -> TaskStanding {
            var task = try Fixtures.task
            task.status = status
            change(&task)
            return TaskStanding(task, isAfter: after)
        }
        #expect(try standing(.done) == .done)
        #expect(try standing(.done) { $0.failed = true } == .failed)
        #expect(try standing(.working) { $0.lost = true } == .closed)
        #expect(try standing(.needs) == .needs)
        #expect(try standing(.needs) { $0.kind = .design } == .design)
        #expect(try standing(.working) == .working)
        #expect(try standing(.queued) { $0.starting = true } == .starting)
        #expect(try standing(.queued) == .queued)
        #expect(try standing(.queued) { $0.waiting = "The usage limit is reached." } == .held)
        #expect(try standing(.queued) { $0.startAt = "2026-12-21T23:00" } == .scheduled)
        #expect(try standing(.planned) == .planned)
        #expect(try standing(.planned, after: true) == .after)
        // One that was stopped can be taken up again, whatever comes before it.
        #expect(try standing(.planned, after: true) { $0.stopped = true } == .stopped)
        // An older Mac says nothing of it.
        #expect(try standing(.planned) { $0.stopped = nil } == .planned)
    }

    @Test func whatATaskWaitsFor() throws {
        func task(_ ref: String, _ wave: Int?, _ status: TaskRow.Status) throws -> TaskRow {
            var task = try Fixtures.task
            (task.ref, task.wave, task.status) = (ref, wave, status)
            return task
        }
        let all = try [task("T1", 1, .done), task("T2", 1, .working), task("T3", 2, .planned), task("T4", nil, .planned)]
        #expect(TaskPage.before(all[2], all).map(\.ref) == ["T2"])
        #expect(TaskPage.before(all[1], all).isEmpty && TaskPage.before(all[3], all).isEmpty)
    }

    @Test func whatAPullRequestSays() {
        #expect(TaskPage.checks(.init(num: 1, checks: "pass", review: "approved"), nil).map(\.word) == ["Checks passed", "Approved"])
        let failing = TaskRest.PR(url: nil, title: nil, label: nil, failing: ["build", "lint"])
        #expect(TaskPage.checks(.init(num: 1, checks: "fail"), failing).map(\.word) == ["Check failed: build", "Check failed: lint"])
        #expect(TaskPage.checks(.init(num: 1, checks: "fail"), nil).map(\.word) == ["Checks failed"])
        func rest(_ label: String) -> TaskRest.PR { .init(url: nil, title: nil, label: label, failing: []) }
        #expect(TaskPage.checks(.init(num: 1, checks: "pass", review: "approved"), rest("Merged")) == [.init(word: "Merged", icon: .tick, tone: .done)])
        // The Mac watches for checks that haven't been posted yet.
        for none in [nil, "none"] {
            #expect(TaskPage.checks(.init(num: 1, checks: none), rest("Watching checks")) == [.init(word: "Checks running", icon: .work, tone: .working)])
        }
        #expect(TaskPage.checks(.init(num: 1, checks: "none", review: "pending"), rest("Watching checks")).map(\.word) == ["Checks running", "Waiting for review"])
        #expect(TaskPage.checks(.init(num: 1), rest("Awaiting review")) == [.init(word: "Waiting for review", icon: .hour, tone: .idle)])
    }

    @Test func whatAnAgentWrote() {
        func plain(_ words: String) -> String { String(AttributedString.said(words).characters) }
        #expect(plain("Ran `cargo test`: **all** pass, *twice*") == "Ran cargo test: all pass, twice")
        #expect(plain("## Done\n\n* one\n- two\n  - three") == "Done\n\n• one\n• two\n  • three")
        // Names and sums aren't Markdown.
        #expect(plain("task_row_two is 2 * 3 * 4 - 1") == "task_row_two is 2 * 3 * 4 - 1")
        let code = AttributedString.said("Ran `it`").runs.first { $0.font == TypeStyle.code }
        #expect(code != nil)
        let links = AttributedString.said("[a](https://example.com) [b](src/main.rs)").runs.compactMap(\.link)
        #expect(links.map(\.absoluteString) == ["https://example.com"])
    }

    // MARK: - Waves

    private func waves(_ counts: (done: Int, total: Int)...) -> [GoalRest.Wave] {
        counts.enumerated().map { .init(wave: $0 + 1, name: nil, state: "", total: $1.total, done: $1.done, failed: 0, stopAfter: false) }
    }

    @Test func theWaveThatIsOn() throws {
        let some = waves((2, 2), (1, 3), (0, 2))
        #expect(GoalTasks.current(some) == 2 && GoalTasks.place(2, some) == "Wave 2 of 3")
        #expect(GoalTasks.current(waves((2, 2))) == nil)
        var task = try Fixtures.task
        task.wave = 3
        #expect(GoalTasks.isAfter(task, 2) && !GoalTasks.isAfter(task, 3) && !GoalTasks.isAfter(task, nil))
        #expect(some.map(GoalTasks.count) == ["2 tasks", "1 of 3", "2 tasks"])
    }

    /// Only a row of more than two that are done, and never all there are.
    @Test func finishedWavesFold() {
        #expect(GoalTasks.folded(waves((1, 1), (1, 1), (0, 1))) == 0)
        #expect(GoalTasks.folded(waves((1, 1), (1, 1), (1, 1), (0, 1), (1, 1))) == 3)
        #expect(GoalTasks.folded(waves((1, 1), (1, 1), (1, 1))) == 0)
    }

    @Test func whichWavesAreOpen() throws {
        let some = waves((3, 3), (0, 20), (0, 21))
        #expect(some.map { GoalTasks.isOpen($0, []) } == [false, true, false])
        var task = try Fixtures.task
        task.status = .working
        #expect(GoalTasks.isOpen(some[2], [task]))
    }

    // MARK: - Times

    @Test func timesOnTheMac() throws {
        let words = ["2026-12-21T23:00", "2026-12-22T08:05", "2026-12-24T12:00", "2027-01-04T00:15", "soon"].map(clock.words)
        #expect(words == ["11:00 PM", "8:05 AM tomorrow", "12:00 PM on Thursday", "12:15 AM on Jan 4", "soon"])
        #expect(clock.tonight.map(clock.text) == "2026-12-21T23:00" && clock.text(clock.nextQuarter) == "2026-12-21T21:45")
        #expect(clock.morning(nil).map(clock.text) == "2026-12-22T08:00")
        var late = clock
        late.now = try #require(clock.date("2026-12-21T23:00"))
        #expect(late.tonight == nil)
    }

    @Test func howLongAgo() {
        let now = clock.now
        #expect([20, 90, 3 * 3600, 50 * 3600].map { Ago.words(now - $0, now) } == ["Just now", "1m ago", "3h ago", "2d ago"])
    }
}
