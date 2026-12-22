import Foundation
import Testing
@testable import Taskboard

@MainActor
struct IdeaTests {
    private func idea(_ changes: [String: Any] = [:]) throws -> Idea {
        try JSONDecoder.phone.decode(Idea.self, from: Fixtures.json(Fixtures.read("/phone/ideas/I4", changes)))
    }

    private func answered() throws -> Idea {
        var round = Fixtures.read("/phone/ideas/I4")["report"] as! [String: Any]
        round["answers"] = ["who-pays": "The buyer"]
        return try idea(["questions": 0, "report": round])
    }

    // MARK: - What it says

    @Test func itsStages() throws {
        func stage(_ changes: [String: Any]) throws -> IdeaReading.Stage { IdeaReading(try idea(changes)).stage }
        #expect(try stage(["state": "new", "report": NSNull()]) == .new)
        #expect(try stage(["state": "digging"]) == .researching && stage(["planning": true]) == .planning)
        #expect(try stage(["error": "It took too long."]) == .stopped)
        #expect(try stage([:]) == .asking && stage(["questions": 0]) == .reported)
        #expect(try stage(["state": "planned", "goal": "G9"]) == .planned)
        #expect(try stage(["state": "shelved"]) == .shelved && stage(["state": "dropped"]) == .dropped)
        // What the Mac refuses isn't offered.
        for changes in [["state": "digging"], ["planning": true], ["state": "planned", "goal": "G9"], ["state": "shelved"]] as [[String: Any]] {
            #expect(!IdeaReading(try idea(changes)).hasMore)
        }
    }

    @Test func itsQuestion() throws {
        let open = IdeaReading(try idea())
        #expect(open.question == .init(id: "who-pays", text: "Who can split a card?", choices: ["The buyer", "Anyone holding it"]))
        #expect(open.buttons.map(\.label) == ["Plan it without answers", "Send answer"])
        #expect(IdeaReading(try idea(), hasDraft: true).buttons.map(\.label) == ["Send and plan", "Send answer"])
        let done = IdeaReading(try answered())
        #expect(done.question == nil && done.answered == [.init(question: "Who can split a card?", answer: "The buyer")] && done.buttons.map(\.label) == ["Plan it"])
    }

    @Test func itsReport() throws {
        let report = try #require(try idea().report?.report)
        #expect(ReportParts(report).gist == "Balances already allow part payments.")
        #expect(ReportParts(report).facts.map(\.words) == ["Fits", "Medium size", "Low risk"])
        let old = ReportParts(.init(verdict: "doesnt_fit", why: "It’s another shop.", blocks: nil))
        #expect(old.gist == "It’s another shop." && old.facts.map(\.words) == ["Doesn’t fit"])
        #expect(ReportParts(.init(verdict: "someday", why: nil, blocks: nil)).facts.isEmpty)
    }

    @Test func itsGroup() async throws {
        let mac = StandInMac()
        mac.fill()
        let all = try await FrameSetup(mac)
        func read(_ state: IdeaRow.State) async throws -> [Together<IdeaRow>.Placed] {
            let some = Together<IdeaRow>({ $0.ideas(state: state) }) { $0.updatedAt > $1.updatedAt }
            some.follow([all.store])
            try await eventually { !some.isUnknown }
            return some.rows
        }
        let groups = try await IdeaGroups(
            reported: read(.reported), researching: read(.digging), new: read(.new), planned: read(.planned), readyGoals: ["\(all.store.id) G9"]
        )
        func refs(_ some: [Together<IdeaRow>.Placed]) -> Set<String> { Set(some.map(\.item.ref)) }
        #expect(refs(groups.toDecide) == ["I4", "I5", "I6", "I11"] && groups.toDecide.prefix(2).allSatisfy { $0.item.questions == 1 })
        #expect(refs(groups.withClaude) == ["I7", "I8"] && refs(groups.new) == ["I9", "I10"] && refs(groups.planned) == ["I12"])
    }

    // MARK: - What it does

    private func open(_ ref: String = "I4") async throws -> (IdeaModel, FrameSetup) {
        let mac = StandInMac()
        mac.fill()
        let all = try await FrameSetup(mac), place = IdeaPlace(mac: all.store.id, ref: ref)
        all.frame.open(place, in: .ideas)
        let model = IdeaModel(place, on: all.store, in: all.frame)
        try await eventually("It was never read") { model.page.value != nil }
        model.ideaChanged()
        return (model, all)
    }

    @Test func answering() async throws {
        let (model, all) = try await open()
        await model.act(.answer)
        #expect(model.isMissing && all.mac.asked("POST", "/ideas/I4/answer").isEmpty)
        model.answer = "The buyer"
        #expect(!model.isMissing && all.frame.drafts.hasAnswer(to: model.place) && model.reading?.buttons.first?.label == "Send and plan")
        all.mac.set { $0.refuses[Target.base + "/ideas/I4/answer"] = "conflict" }
        await model.act(.answer)
        #expect(model.failure?.again == "Send again" && model.answer == "The buyer", "It's still there to send")
        all.mac.set { $0.refuses = [:] }
        await model.act(.answer)
        #expect(model.failure == nil && !all.frame.drafts.hasAnswer(to: model.place) && all.mac.asked("POST", "/ideas/I4/plan").isEmpty)
        #expect(try all.sent("/ideas/I4/answer") == plain(["round": 9, "question": "who-pays", "answer": "The buyer"]))
    }

    @Test func sendingAndPlanning() async throws {
        let (model, all) = try await open()
        model.answer = "The buyer"
        await model.act(.plan)
        let posts = all.mac.asked.filter { $0.method == "POST" }.map(\.target)
        #expect(posts == ["/ideas/I4/answer", "/ideas/I4/plan"].map { Target.base + $0 })
    }

    /// What was done before the connection went isn't done twice.
    @Test func aLostAnswer() async throws {
        let (model, all) = try await open()
        all.mac.set { $0.losesAnswers = true }
        await model.act(.plan)
        #expect(model.failure?.words == "Not planned. Studio didn’t answer in time.")
        await model.act(.plan)
        func id(_ asked: StandInMac.Asked) -> String? { (try? JSONSerialization.jsonObject(with: asked.body!) as? [String: Any])?["request_id"] as? String }
        let ids = all.mac.asked("POST", "/ideas/I4/plan").map(id)
        #expect(ids.count == 2 && ids[0] != nil && ids[0] == ids[1])
    }

    @Test(arguments: [(IdeaAct.shelve, "shelve", "shelved"), (.drop, "drop", "dropped")])
    func puttingItBy(_ act: IdeaAct, _ path: String, _ word: String) async throws {
        let (model, all) = try await open()
        model.answer = "The buyer"
        await model.act(act)
        #expect(all.mac.asked("POST", "/ideas/I4/\(path)").count == 1 && all.frame.isAtRoot && !all.frame.drafts.hasAnswer(to: model.place))
        #expect(all.frame.undos.map(\.text) == ["“Let people split a card between friends” \(word)"] && all.frame.undos[0].undo == nil)
    }

    /// Its goal was dropped, and it was planned again.
    @Test func itsNextGoal() async throws {
        let (model, all) = try await open("I11")
        try await eventually { model.goal?.value?.ref == "G9" }
        for goal in [nil, "G3"] as [String?] {
            all.mac.say(at: "/phone/ideas/I11") { $0["goal"] = goal ?? NSNull() }
            await model.refresh()
            model.ideaChanged()
            try await eventually { model.goal?.value?.ref == goal }
        }
    }

    @Test func openingItsPlan() async throws {
        let (model, all) = try await open("I11")
        try await eventually { model.reading?.stage == .ready }
        await model.act(.openPlan("G9"))
        #expect(all.frame.tab == .ideas && all.frame.paths[.ideas]?.count == 2)
    }
}
