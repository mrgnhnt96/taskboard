import Foundation
import SwiftUI
import Testing
@testable import Taskboard

/// What the pages of a goal, a task and a backlog item ask of the Mac.
@MainActor
struct WorkPageTests {
    private var settings: UserDefaults { UserDefaults(suiteName: "test-\(UUID().uuidString)")! }

    private func body(_ asked: StandInMac.Asked?) throws -> [String: String] {
        let fields = try JSONSerialization.jsonObject(with: #require(asked?.body)) as? [String: Any] ?? [:]
        return fields.filter { $0.key != "request_id" }.mapValues { "\($0)" }
    }

    // MARK: - Buttons

    /// `!` asks for Face ID and `*` is the main one.
    private func titles(_ buttons: [WorkButton]) -> [String] { buttons.map { ($0.isMain ? "*" : "") + $0.title + ($0.face ? "!" : "") } }

    @Test func aGoalsButtons() async throws {
        let setup = try Setup()
        try await setup.connect()
        let page = GoalPage(mac: setup.store, ref: "G3")
        func shown(_ can: [Can], needs: [NeedsItem] = [], _ change: (inout GoalRow) -> Void = { _ in }) throws -> [String] {
            var goal: Goal = try Fixtures.read("/phone/goals/3")
            (goal.row.active, goal.row.needs, goal.row.done, goal.rest.can) = (0, 0, 0, can)
            change(&goal.row)
            return titles(page.buttons(goal, GoalStanding(goal.row, needs: needs)))
        }
        #expect(try shown([.pause, .stop]) { $0.active = 1 } == ["Pause"])
        #expect(try shown([.pause], needs: [Fixtures.need(.question)]) == ["Pause", "*Answer"])
        #expect(try shown([.pause], needs: [Fixtures.need(.design)]) == ["Pause", "*See the design"])
        #expect(try shown([.pause], needs: [Fixtures.need(.failed)]) == ["Pause", "*See what failed"])
        #expect(try shown([.pause, .restart], needs: [Fixtures.need(.lost)]) == ["Pause", "*Restart!"])
        #expect(try shown([.unpause]) { $0.paused = true } == ["*Resume!"])
        #expect(try shown([.unpause], needs: [Fixtures.need(.question)]) { $0.paused = true } == ["Resume!", "*Answer"])
        #expect(try shown([.pause]) { $0.stuck = "Waits for the usage limit." } == ["Pause", "*Run now anyway!"])
        #expect(try shown([.run, .runAt]) { $0.state = .ready } == ["Run later", "*Run now!"])
        #expect(try shown([.run, .runAt]) { $0.done = 2 } == ["Run later", "*Run the rest!"])
        #expect(try shown([.run, .runAt, .unschedule]) { ($0.state, $0.startAt) = (.ready, "2026-12-21T23:00") } == ["Change time", "*Run now!"])
        #expect(try shown([]) { $0.state = .finished }.isEmpty)
        var review = try Fixtures.need(.stage)
        (review.wave, review.can, review.faceId) = (1, [.continue], [])
        #expect(try shown([.pause, .continue], needs: [review]) == ["*Continue"])
        review.faceId = [.continue]
        #expect(try shown([.pause, .continue], needs: [review]) == ["*Continue!"])
    }

    @Test func aTasksButtons() async throws {
        let setup = try Setup()
        try await setup.connect()
        let page = TaskPage(mac: setup.store, ref: "T11")
        var task: BoardTask = try Fixtures.read("/phone/tasks/11")
        func shown(_ standing: TaskStanding, _ can: [Can]) -> [String] {
            task.rest.can = can
            return titles(page.buttons(task, standing))
        }
        #expect(shown(.planned, [.start, .startAt]) == ["Start later", "*Start now!"])
        // The Mac offers to start what waits for another. The page doesn't.
        #expect(shown(.after, [.start, .startAt]) == [])
        #expect(shown(.stopped, [.start, .startAt, .resume]) == ["Start again!", "*Resume!"])
        #expect(shown(.failed, [.tryAgain]) == ["*Try again!"])
        #expect(shown(.closed, [.resume]) == ["*Restart!"])
        #expect(shown(.held, [.start, .startAt]) == ["*Start now anyway!"])
        #expect(shown(.needs, [.answer, .stop]) == ["*Answer"] && shown(.design, [.approve, .stop]) == ["*See the design"])
        #expect(shown(.working, [.stop]) == [] && shown(.done, []) == [])
        task.row.startAt = "2026-12-21T23:00"
        #expect(shown(.scheduled, [.start, .startAt, .unschedule]) == ["Change time", "*Start now!"])
    }

    /// Resuming a stopped task takes up its conversation; starting again doesn't.
    @Test func aStoppedTask() async throws {
        let setup = try Setup()
        try await setup.connect()
        let page = TaskPage(mac: setup.store, ref: "T22")
        var task: BoardTask = try Fixtures.read("/phone/tasks/11")
        (task.row.ref, task.rest.can) = ("T22", [.start, .resume])
        let buttons = page.buttons(task, .stopped)
        buttons[1].press()
        try await eventually { !setup.mac.asked("POST", "/tasks/22/resume").isEmpty }
        let resumed = setup.mac.asked("POST", "/tasks/22/resume").first
        #expect(try resumed?.face == true && body(resumed) == ["mode": "reopen"])
        try await Task.sleep(for: .milliseconds(50))
        buttons[0].press()
        try await eventually { !setup.mac.asked("POST", "/tasks/22/start").isEmpty }
        #expect(try body(setup.mac.asked("POST", "/tasks/22/start").first) == ["mode": "new"])
    }

    // MARK: - When it doesn't happen

    @Test func whyItDidNotHappen() throws {
        let studio = try Setup().store
        func words(_ error: MacError) -> String? { Doing.trouble(.run, error, on: studio)?.words }
        func refused(_ code: Refusal.Code, _ status: Int = 409, _ text: String = "It said why.") -> MacError {
            .refused(Refusal(Answer(status: status, headers: [:], body: Data(#"{"error":"\#(text)","code":"\#(code.rawValue)"}"#.utf8))))
        }
        #expect(words(.faceCancelled) == nil)
        #expect(words(.lost) == "Not started. Studio didn’t answer in time.")
        #expect(words(refused(.alreadyHandled)) == "Already started on Studio.")
        #expect(words(refused(.conflict)) == "It said why.")
        #expect(words(refused(.failed, 500)) == "Not started. It said why.")
        #expect(Doing.trouble(.run, refused(.alreadyHandled), on: studio)?.again == nil)
        #expect(Doing.trouble(.stopAll, .lost, on: studio)?.again == "Stop all again")
    }

    /// After a lost answer the same request goes again, so it's done once.
    @Test func askingAgain() async throws {
        let setup = try Setup()
        try await setup.connect()
        let doing = Doing()
        var results = 0
        func asked() throws -> [String] {
            try setup.mac.asked("POST", "/goals/3").map { asked in
                let fields = try JSONSerialization.jsonObject(with: asked.body ?? Data()) as? [String: Any]
                return fields?["request_id"] as? String ?? ""
            }
        }
        setup.mac.set { $0.losesAnswers = true }
        doing.perform(.pause, on: setup.store) { .pause("G3") } then: { _ in results += 1 }
        #expect(doing.isBusy)
        try await eventually { !doing.isBusy }
        #expect(doing.trouble?.again == "Pause again" && results == 0)
        setup.mac.set { $0.losesAnswers = false }
        try await eventually { setup.store.isConnected }
        doing.again()
        try await eventually { results == 1 }
        #expect(try doing.trouble == nil && Set(asked()).count == 1)

        // A refusal was an answer: the next try is a new request.
        setup.mac.set { $0.refuses[Target.path("goals", "3")] = "failed" }
        doing.perform(.pause, on: setup.store) { .pause("G3") }
        try await eventually { doing.trouble != nil }
        setup.mac.set { $0.refuses = [:] }
        doing.again()
        try await eventually { !doing.isBusy && doing.trouble == nil }
        #expect(try Set(asked()).count == 3)
    }

    // MARK: - Backlog

    @Test func anItemDroppedAndReopened() async throws {
        let setup = try Setup()
        try await setup.connect()
        let frame = Frame(setup.macs, settings: settings), doing = Doing()
        let issue = (try Fixtures.read("/phone/backlog/7") as Taskboard.Issue).row
        frame.dropped(issue, on: setup.store, doing)
        #expect(frame.dropped.map(\.issue.ref) == ["B7"] && frame.undos.map(\.text) == ["“The cart forgets a discount code” dropped"])
        frame.undos[0].undo?()
        try await eventually { frame.dropped.isEmpty }
        #expect(setup.mac.asked("POST", "/backlog/7/reopen").first?.face == false)
    }

    @Test func anItemsButtons() async throws {
        let setup = try Setup()
        try await setup.connect()
        let page = IssuePage(mac: setup.store, ref: "B7")
        var issue: Taskboard.Issue = try Fixtures.read("/phone/backlog/7")
        #expect(titles(page.buttons(issue, true)) == ["Drop", "*Start!"])
        issue.rest.state = "drop"
        #expect(titles(page.buttons(issue, false)) == ["*Reopen"])
        issue.rest.state = "fixed"
        #expect(page.buttons(issue, false).isEmpty)
    }

    // MARK: - Ways in and out

    @Test func answeringOpensTheItem() throws {
        let setup = try Setup(), frame = Frame(setup.macs, settings: settings)
        frame.go(to: .goals)
        frame.open(WorkPlace(setup.store, .goal("G3")))
        frame.answer("k_one", on: setup.store)
        #expect(frame.tab == .needs && frame.paths[.needs] == NavigationPath([NeedsPlace.item(mac: setup.store.id, key: "k_one")]))
        #expect(frame.paths[.goals]?.count == 1)
        frame.go(to: .goals)
        frame.answer(nil, on: setup.store)
        #expect(frame.tab == .needs)
    }

    // MARK: - Search

    @Test func searching() async throws {
        let setup = try Setup()
        try await setup.connect()
        let settings = settings, search = Searching(settings: settings, pause: .zero)
        await search.look(for: " gift card ", on: setup.macs.all)
        #expect(search.words == "gift card" && !search.isLooking && search.silent.isEmpty)
        let kinds = Set(setup.mac.asked("GET", "/search").compactMap { URLComponents(string: $0.target)?.queryItems?.first { $0.name == "kind" }?.value })
        #expect(kinds == ["goal", "task", "issue"])
        #expect(search.found[.task]?.first?.hit.goal?.ref == "G3")

        await search.look(for: "gift cards for dogs", on: setup.macs.all)
        #expect(search.words == "gift cards for dogs" && search.isEmpty && search.silent.isEmpty)
        setup.mac.set { $0.refuses[Target.path("search")] = "bad_request" }
        await search.look(for: "gi", on: setup.macs.all)
        #expect(search.words == nil && search.isEmpty && search.silent.isEmpty)
        setup.mac.set { $0.refuses[Target.path("search")] = "failed" }
        await search.look(for: "gift", on: setup.macs.all)
        #expect(search.silent == ["Studio"] && search.isEmpty)
        await search.look(for: "", on: setup.macs.all)
        #expect(search.words == nil && search.silent.isEmpty)
    }

    @Test func theLastLettersWin() async throws {
        let setup = try Setup()
        try await setup.connect()
        let search = Searching(settings: settings, pause: .milliseconds(20))
        search.follow(setup.macs.all)
        for end in ["gift", "gift car", "gift card"] { search.text = end }
        try await eventually { search.words == "gift card" && !search.isEmpty }
        let asked = Set(setup.mac.asked("GET", "/search").compactMap { URLComponents(string: $0.target)?.queryItems?.first { $0.name == "q" }?.value })
        #expect(asked == ["gift card"])
        search.text = ""
        try await eventually { search.words == nil && search.isEmpty }
    }

    @Test func recentSearches() {
        let settings = settings, search = Searching(settings: settings)
        for word in ["one", "two", "three", "four", "five", "six", " ONE ", "", "seven"] { search.keep(word) }
        #expect(search.recent == ["seven", "ONE", "six", "five", "four", "three"])
        #expect(Searching(settings: settings).recent == search.recent)
        #expect(SearchGroup.order(from: .issue) == [.issue, .goal, .task] && SearchGroup.order(from: .goal) == [.goal, .task, .issue])
    }
}
