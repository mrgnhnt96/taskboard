import Foundation
import Testing
@testable import Taskboard

/// What it hears is said by the test.
@MainActor final class ToldListener: Listener {
    var trouble: ListenError?
    private(set) var isOn = false
    private(set) var restarts = 0
    private var hear: (@MainActor (Heard) -> Void)?

    func start(_ hear: @escaping @MainActor (Heard) -> Void) async throws(ListenError) {
        if let trouble { throw trouble }
        self.hear = hear
        isOn = true
    }

    func again() { restarts += 1 }
    func stop() { isOn = false }
    func say(_ heard: Heard) { hear?(heard) }
}

/// A frame on one stand-in Mac, with drafts of its own.
@MainActor struct FrameSetup {
    let mac: StandInMac
    let setup: Setup
    let frame: Frame
    let files: Files
    let listener = ToldListener()
    var store: MacStore { setup.store }

    init(_ mac: StandInMac = StandInMac(), files: Files = .temporary) async throws {
        self.mac = mac
        self.files = files
        setup = try Setup(mac)
        try await setup.connect()
        frame = Frame(setup.macs, settings: UserDefaults(suiteName: "test-\(UUID().uuidString)")!, drafts: files)
        frame.makeListener = { [listener] in listener }
    }

    /// The form, once it knows the projects.
    func form(_ thing: NewThing, _ words: String = "", detail: String = "") async throws -> Composer {
        frame.write(thing)
        let form = try #require(frame.composing)
        if !words.isEmpty { form.type(words, in: .words) }
        if !detail.isEmpty { form.type(detail, in: .detail) }
        try await eventually("It never read the projects") { !form.projects.isUnknown && form.home != nil }
        return form
    }

    /// The fields of what was posted last, without its id.
    func sent(_ path: String) throws -> NSObject {
        try plain(Fixtures.withoutId(#require(mac.asked("POST", path).last?.body)))
    }
}

@MainActor
struct DraftTests {
    @Test func areKept() {
        let files = Files.temporary, drafts = Drafts(files), ask = AskPlace(idea: .init(mac: "m", ref: "I4"), round: 9, question: "who")
        drafts[.task].words = "Fix it"
        drafts[ask] = "The buyer"
        let later = Drafts(files)
        #expect(later[.task].words == "Fix it" && later[.idea] == Draft() && later[ask] == "The buyer")
        later[.task].clear()
        #expect(!Drafts(files)[.task].hasWords)
    }

    @Test func answersAreTheIdeasOwn() {
        let drafts = Drafts(.temporary), four = IdeaPlace(mac: "m", ref: "I4"), other = IdeaPlace(mac: "m", ref: "I40")
        drafts[AskPlace(idea: other, round: 1, question: "who")] = "Me"
        #expect(drafts.hasAnswer(to: other) && !drafts.hasAnswer(to: four))
        drafts[AskPlace(idea: four, round: 1, question: "who")] = " "
        #expect(!drafts.hasAnswer(to: four))
        drafts.dropAnswers(to: four)
        #expect(drafts.hasAnswer(to: other))
        drafts.dropAnswers(to: other)
        #expect(!drafts.hasAnswer(to: other))
    }

    /// A goal is one text, the others have a title and details.
    @Test func wordsMoveBetweenKinds() {
        let task = Draft(words: "Fix the footer", detail: "Two links\n\nare dead."), goal = Draft(words: "Fix the footer\n\nTwo links\n\nare dead.")
        #expect(task.carried(from: .task, to: .goal) == ("Fix the footer\n\nTwo links\n\nare dead.", ""))
        #expect(goal.carried(from: .goal, to: .idea) == ("Fix the footer", "Two links\n\nare dead."))
        #expect(task.carried(from: .task, to: .issue) == ("Fix the footer", "Two links\n\nare dead."))
        #expect(Draft(words: "One line").carried(from: .goal, to: .task) == ("One line", ""))
    }

    @Test func quoting() {
        #expect("Fix\n the  footer".quoted == "“Fix the footer”")
        #expect(String(repeating: "a", count: 41).quoted == "“\(String(repeating: "a", count: 39))…”")
    }
}

@MainActor
struct ComposerTests {
    // MARK: - Sending

    @Test func aGoalOpensItsPlan() async throws {
        let all = try await FrameSetup(), form = try await all.form(.goal, "Email people when their order ships, with a link to track it.")
        #expect(form.sendLabel == "Plan" && !form.needsFace)
        form.setRun(true)
        #expect(form.sendLabel == "Plan and run" && form.needsFace)
        await form.send()
        #expect(form.failure == nil && form.isOver && all.frame.composing == nil && all.frame.tab == .goals && !all.frame.isAtRoot)
        let asked = try #require(all.mac.asked("POST", "/phone/goal-plans").first)
        #expect(asked.face && !all.frame.drafts[.goal].hasWords && all.frame.drafts[.goal].project == "webapp")
    }

    @Test func aTask() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, "  Fix the footer links ")
        #expect(form.sendLabel == "Start now")
        await form.send()
        #expect(all.frame.undos.map(\.text) == ["“Fix the footer links” started on Studio"])
        all.frame.undos.last?.undo?()
        #expect(all.frame.tab == .goals && all.frame.paths[.goals]?.count == 1)
        #expect(try all.sent("/tasks") == plain(["title": "Fix the footer links", "project": "webapp", "pickup": ["mode": "new"]]))
        try await all.form(.task, "Another").send(.save)
        #expect(all.frame.undos.last?.text == "“Another” saved in webapp" && all.mac.asked("POST", "/tasks").last?.face == false)
    }

    @Test func aProjectWithoutACheckout() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, "Write it up")
        try await eventually { form.homes.count == 2 }
        form.choose(try #require(form.homes.first { $0.project == "notes" }))
        #expect(form.sendLabel == "Save" && !form.needsFace)
        form.change(to: .goal)
        #expect(form.homes.map(\.project) == ["webapp"], "Nothing can be planned there")
    }

    @Test func anIdeaAndItsResearch() async throws {
        let all = try await FrameSetup(), form = try await all.form(.idea, "Split a card")
        form.setDig(true)
        #expect(form.sendLabel == "Save and research")
        await form.send()
        let undo = try #require(all.frame.undos.first)
        #expect(undo.text == "“Split a card” saved. Claude is researching it." && undo.verb == "Open" && all.mac.asked("POST", "/ideas/I4/dig").count == 1)
        // The idea is there even when the research can't start.
        all.mac.set { $0.refuses[Target.base + "/ideas/I4/dig"] = "unavailable" }
        let other = try await all.form(.idea, "Split it")
        other.setDig(true)
        await other.send()
        #expect(other.isOver && all.frame.undos.last?.text == "“Split it” saved. Claude isn't installed on Studio.")
    }

    @Test func aBacklogItem() async throws {
        let all = try await FrameSetup(), form = try await all.form(.issue, "The cart forgets")
        form.setKind(.gap)
        await form.send()
        #expect(all.frame.undos.map(\.text) == ["“The cart forgets” added to webapp’s backlog"])
        all.frame.undos.last?.undo?()
        #expect(all.frame.tab == .ideas && all.frame.paths[.ideas]?.count == 1)
        #expect(try all.sent("/backlog").value(forKey: "kind") as? String == "gap")
    }

    @Test func nothingWritten() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, " ")
        await form.send()
        #expect(form.isMissing && !form.isOver && all.mac.asked.allSatisfy { $0.method == "GET" })
        form.type("a", in: .words)
        #expect(!form.isMissing)
    }

    /// The Mac may have done it, so the same is sent under the same id until it changes.
    @Test func aLostAnswer() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, "Fix the footer links")
        all.mac.set { $0.losesAnswers = true }
        await form.send()
        #expect(form.failure == .init(words: "Not started. Studio didn’t answer in time.", again: "Start again", how: .main) && !form.isOver)
        #expect(form.text(.words) == "Fix the footer links")
        await form.send()
        form.type("Fix the footer", in: .words)
        #expect(form.failure == nil)
        await form.send()
        func id(_ asked: StandInMac.Asked) -> String? { (try? JSONSerialization.jsonObject(with: asked.body!) as? [String: Any])?["request_id"] as? String }
        let ids = all.mac.asked("POST", "/tasks").map(id)
        #expect(ids.count == 3 && ids[0] == ids[1] && ids[1] != ids[2])
    }

    @Test func theBacklogHasItAlready() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, "The cart forgets codes")
        all.mac.set { $0.refuses[Target.base + "/tasks"] = "backlog_match" }
        await form.send()
        guard case let .match(matches) = form.sheet else { return #expect(Bool(false), "It didn't ask") }
        #expect(matches.map(\.ref) == ["B7"] && form.failure == nil)
        all.mac.set { $0.refuses = [:] }
        await form.start(matches[0])
        #expect(all.mac.asked("POST", "/backlog/7/promote").count == 1 && all.frame.undos.last?.text == "“The cart forgets a discount code” started on Studio")
        let other = try await all.form(.task, "The cart forgets codes")
        await other.send(.anew)
        #expect(try all.sent("/tasks").value(forKey: "not_backlog") as? Bool == true)
    }

    // MARK: - Leaving and changing

    @Test func leaving() async throws {
        let all = try await FrameSetup(), empty = try await all.form(.idea)
        empty.leave()
        #expect(empty.isOver && all.frame.composing == nil)
        let form = try await all.form(.idea, "Split a card")
        form.leave()
        guard case .keep = form.sheet else { return #expect(Bool(false), "It didn't ask") }
        form.keepDraft()
        let again = try await all.form(.idea)
        #expect(again.text(.words) == "Split a card")
        again.deleteDraft()
        #expect(again.isOver && !Drafts(all.files)[.idea].hasWords)
    }

    @Test func anotherKind() async throws {
        let all = try await FrameSetup()
        all.frame.drafts[.idea] = Draft(words: "Old", detail: "Older")
        let form = try await all.form(.goal, "New\n\nNewer")
        form.change(to: .task)
        #expect(form.thing == .task && form.text(.words) == "New" && form.text(.detail) == "Newer" && !all.frame.drafts[.goal].hasWords)
        form.change(to: .idea)
        guard case let .clash(words) = form.sheet else { return #expect(Bool(false), "It didn't ask") }
        #expect(form.thing == .task && all.frame.drafts[.idea].words == "Old", "Nothing moves until it's settled")
        form.settle(words, adding: true)
        #expect(form.thing == .idea && form.text(.words) == "Old" && form.text(.detail) == "Older\n\nNew\n\nNewer" && !all.frame.drafts[.task].hasWords)
    }

    // MARK: - Dictation

    @Test func wordsGoInAtTheCursor() async throws {
        let all = try await FrameSetup(), form = try await all.form(.task, "Fix links")
        form.moved(to: 3..<3, in: .words)
        await form.listen()
        #expect(form.isListening && all.listener.isOn)
        all.listener.say(.words("the footer"))
        #expect(form.text(.words) == "Fix the footer links" && form.cursor == 14..<14)
        all.listener.say(.words("the header"))
        #expect(form.text(.words) == "Fix the header links", "It's corrected, not added")
        all.listener.say(.kept)
        all.listener.say(.words("and menu"))
        #expect(form.text(.words) == "Fix the header and menu links")
        // Typing keeps what was heard.
        form.type("Fix the header and menu links now", in: .words)
        all.listener.say(.words("please"))
        #expect(form.text(.words) == "Fix the header and menu links now please")
        form.moved(to: nil, in: .detail)
        all.listener.say(.words("They’re dead"))
        #expect(form.text(.detail) == "They’re dead" && form.text(.words).hasSuffix("now please"))
        form.stopListening()
        all.listener.say(.words("lost"))
        #expect(!all.listener.isOn && form.text(.detail) == "They’re dead" && form.levels == Composer.silence)
    }

    @Test func whatStopsIt() async throws {
        let all = try await FrameSetup(), form = try await all.form(.idea, "Split")
        all.listener.trouble = .denied
        await form.listen()
        #expect(!form.isListening && form.listenTrouble == .denied && form.text(.words) == "Split")
        all.listener.trouble = nil
        await form.listen()
        #expect(form.isListening && form.listenTrouble == nil)
        all.listener.say(.ended)
        #expect(!form.isListening)
        await form.listen()
        await form.send()
        #expect(!all.listener.isOn && form.isOver)
    }

    @Test func joining() {
        #expect(Composer.join("", "Fix it", "") == ("Fix it", 6))
        #expect(Composer.join("Fix", "it", ".") == ("Fix it.", 6))
        #expect(Composer.join("Fix ", "it", "now") == ("Fix it now", 6))
        #expect(Composer.join("Fix\n", "it", " now") == ("Fix\nit now", 6))
    }

    @Test func aTranscriptThatStartsOver() {
        #expect(SpeechListener.startsOver("Fix the footer links on every page", "And the"))
        #expect(!SpeechListener.startsOver("Fix the footer", "Fix the"))
        #expect(!SpeechListener.startsOver("Fix the footer links on every page", "Fix it"))
    }
}
