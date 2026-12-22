import Foundation
import Testing
@testable import Taskboard

/// What waits on the owner: every kind of it answered from the phone, put off, or handled somewhere else.
@MainActor
struct NeedsTests {
    private let setup: Setup
    private let desk: NeedsDesk
    private let settings = UserDefaults(suiteName: "needs-tests-\(UUID().uuidString)")!

    private static let question = "k_Vb81nXw2RkCq", picker = "k_c4TzY7uPq1Hs", design = "k_Lw0eRr5Jm8Na", todo = "k_Zx3Qd6BvT2fg"
    private static let stage = "k_h9UkMe1WsY7o", failed = "k_P2jXn8Ga4VtC", lost = "k_mB6rEq0Kz5Dy", plan = "k_S7wLc3FhN9iu"
    private static let later = "k_Yt5bNs2KdW0r"

    init() throws {
        setup = try Setup()
        desk = NeedsDesk(settings: settings, pause: .milliseconds(60))
    }

    private func open() async throws {
        try await setup.connect()
        desk.follow(setup.macs.all)
        try await eventually("The lists never came") { desk.rows.count == 10 && !desk.putOff.isEmpty && desk.handled.total == 1 }
    }

    private func matter(_ key: String) throws -> Matter { try #require(desk.matter(setup.store.id, key)) }
    private func sent(_ path: String) -> [Any] { setup.mac.asked("POST", path).compactMap { $0.body.flatMap { try? JSONSerialization.jsonObject(with: $0) } } }
    /// An answer the Mac holds until then, on its own clock.
    private func held(_ item: NeedsItem, until: Date) throws -> HeldAnswer {
        let minute = DateFormatter()
        minute.locale = Locale(identifier: "en_US_POSIX")
        minute.timeZone = setup.store.mac.flatMap { TimeZone(identifier: $0.tz) }
        minute.dateFormat = "yyyy-MM-dd'T'HH:mm"
        return try #require(HeldAnswer(mac: setup.store, item: item, said: "Cart", until: minute.string(from: until)))
    }

    private func isListed(_ matter: Matter) -> Bool { desk.rows.contains { $0 === matter } }

    // MARK: - The list

    @Test func theMostUrgentLeadsAndTheRestAreGrouped() async throws {
        try await open()
        let urgent = desk.rows.prefix { $0.item.urgent }, rest = desk.rows.dropFirst(urgent.count)
        #expect(!urgent.isEmpty && rest.allSatisfy { !$0.item.urgent })
        #expect(rest.map(\.item.at) == rest.map(\.item.at).sorted())
        #expect(try matter(Self.question).item.headline == "Which page should it link from?")
        #expect(try matter(Self.question).item.quickOptions.map(\.label) == ["Cart", "Account"])
        #expect(try matter(Self.todo).item.quickOptions.isEmpty)
        let groups: [(String, NeedsItem.Kind.Group)] = [
            (Self.question, .agents), (Self.picker, .agents), (Self.stage, .stopped), (Self.failed, .stopped), (Self.lost, .stopped),
            (Self.design, .decide), (Self.plan, .decide), (Self.todo, .todos),
        ]
        for (key, group) in groups { #expect(try matter(key).item.kind.group == group) }
    }

    // MARK: - Questions

    @Test func anOptionIsSentAndTheItemLeavesInPlace() async throws {
        try await open()
        let matter = try matter(Self.question), place = try #require(desk.rows.firstIndex { $0 === matter })
        #expect(!matter.isReady)
        matter.choose(0, of: 0)
        #expect(matter.isReady && matter.answer == "Cart")
        matter.choose(1, of: 0)
        #expect(matter.answer == "Account", "One option at a time")
        await matter.send()
        #expect(matter.outcome == .sent && matter.said == "Account")
        #expect(desk.rows[place] === matter, "It says how it ended where it was")
        #expect(desk.next(after: matter) !== matter)
        let body = try #require(sent("/tasks/12/answer").first as? [String: Any])
        #expect(body["text"] as? String == "Account" && body["for"] as? String == Self.question && body["when"] as? String == "now")
        try await eventually { !isListed(matter) }
    }

    @Test func ownWordsAreAnAnswerToo() async throws {
        try await open()
        let matter = try matter(Self.question)
        matter.draft.words[0] = "  \n"
        #expect(!matter.isReady)
        matter.draft.words[0] = "From the footer"
        await matter.send()
        #expect((sent("/tasks/12/answer").first as? [String: Any])?["text"] as? String == "From the footer")
    }

    @Test func everyPartNeedsAnAnswer() async throws {
        try await open()
        let matter = try matter(Self.question)
        var item = matter.item
        let one = try #require(item.ask?.questions.first)
        var two = one
        two.question = "Which colours?"
        two.multi = true
        item.ask?.questions = [one, two]
        try setup.mac.say("needs", "item", item)
        try await eventually { matter.questions.count == 2 }
        #expect(matter.item.quickOptions.isEmpty, "Several parts are answered on the item's page")
        matter.choose(0, of: 0)
        #expect(!matter.isReady)
        matter.choose(0, of: 1)
        matter.choose(1, of: 1)
        #expect(matter.isReady && matter.draft.picks[1] == [0, 1])
        #expect(matter.answer.contains("Cart") && matter.answer.contains("Account"))
        matter.choose(0, of: 1)
        #expect(matter.draft.picks[1] == [1], "A second tap takes it back")
    }

    @Test func anOlderMacsPickerTakesOnlyItsOwnOptions() async throws {
        try await open()
        let matter = try matter(Self.picker)
        var item = matter.item
        item.can.removeAll { [.pickWords, .pickLater].contains($0) }
        try setup.mac.say("needs", "item", item)
        try await eventually { !matter.takesWords }
        matter.choose(1, of: 0)
        #expect(matter.morning == nil)
        await matter.send()
        #expect(matter.outcome == .sent)
        let body = try #require(sent("/tasks/13/pick").first as? [String: Any])
        #expect(body["answers"] as? [[Int]] == [[1]] && body["other"] == nil && body["when"] == nil, "Nothing it doesn't know")
    }

    @Test func aPickerTakesWordsToo() async throws {
        try await open()
        let matter = try matter(Self.picker)
        #expect(matter.takesWords)
        matter.write("Both, for now", for: 0)
        #expect(matter.isReady && matter.answer == "Both, for now")
        matter.choose(1, of: 0)
        #expect(matter.draft.words[0] == nil && matter.draft.picks[0] == [1], "One or the other")
        matter.choose(1, of: 0)
        #expect(matter.draft.words[0] == "Both, for now", "What was typed isn't thrown away")
        matter.choose(0, of: 0)
        matter.write("Neither ", for: 0)
        #expect(matter.draft.picks[0] == nil)
        await matter.send()
        let body = try #require(sent("/tasks/13/pick").first as? [String: Any])
        #expect(matter.outcome == .sent && body["other"] as? [String] == ["Neither"] && body["answers"] as? [[Int]] == [[]])
    }

    // MARK: - Held until work hours

    private static let heldWords = "k_Nf6hWq9Ez2Tb", heldPicker = "k_u3JxLs7Va5Gm"
    private static let tomorrow = String(Date.now.addingTimeInterval(86_400).ISO8601Format().prefix(11)) + "08:00"

    /// The Mac holds these. The fixtures' went out on a day long gone.
    private func holds(_ change: (inout [NeedsItem]) -> Void = { _ in }) throws {
        let old = try #require(Fixtures.reads.first { $0.route == "/phone/needs/held" })
        var page = try JSONDecoder.phone.decode(Paged<NeedsItem>.self, from: old.answer)
        for place in page.items.indices { page.items[place].held?.until = Self.tomorrow }
        change(&page.items)
        page.total = page.items.count
        let list = try JSONEncoder.phone.encode(page)
        setup.mac.set {
            $0.answers[Target.base + "/phone/needs/held"] = list
            $0.heldUntil = Self.tomorrow
        }
    }

    private func heldMatter(_ key: String) throws -> Matter { desk.matter(setup.store, try #require(desk.heldItem(key, on: setup.store))) }
    private var heldKeys: Set<String> { Set(desk.held(on: setup.macs.all).map(\.item.key)) }

    @Test func whatItsMacHoldsIsShownWhereverItWasAnswered() async throws {
        try holds()
        try await open()
        try await eventually { heldKeys == [Self.heldWords, Self.heldPicker] }
        #expect(try heldMatter(Self.heldWords).said == "The shop, not a person.")
        #expect(try await desk.find(Self.heldPicker, on: setup.store)?.ref == "T16")
        let matter = try heldMatter(Self.heldPicker)
        #expect(matter.outcome?.isHeld == true && matter.canTakeBack)
        // It was taken back on the Mac.
        try holds { $0.removeAll { $0.key == Self.heldPicker } }
        var item = matter.item
        item.held = nil
        try setup.mac.say("needs", "item", item)
        setup.mac.say("held", "{}")
        try await eventually { heldKeys == [Self.heldWords] && matter.outcome == nil }
    }

    @Test func aHeldAnswerThatWasSentFromTheMacWent() async throws {
        try holds()
        try await open()
        try await eventually { heldKeys.count == 2 }
        let matter = try heldMatter(Self.heldWords)
        try holds { $0.removeAll { $0.key == Self.heldWords } }
        setup.mac.say("held", "{}")
        try await eventually { matter.outcome == .sent && heldKeys == [Self.heldPicker] }
    }

    @Test func aHeldAnswerIsChanged() async throws {
        try holds()
        try await open()
        try await eventually { heldKeys.count == 2 }
        let words = try heldMatter(Self.heldWords), picker = try heldMatter(Self.heldPicker)
        setup.mac.set { $0.refuses["/tasks/api/tasks/15/take-back"] = "failed" }
        await words.change { Issue.record("It's still held") }
        #expect(words.outcome?.isHeld == true && words.deed.failure?.act == .takeBack)
        setup.mac.set { $0.refuses = [:] }
        await confirmation { told in await words.change { told() } }
        #expect(words.outcome == nil && words.answer == "The shop, not a person." && !heldKeys.contains(Self.heldWords))
        await picker.change()
        #expect(picker.draft.words[0] == "Five years, as the law asks." && picker.isReady)
    }

    @Test func aHeldAnswerGoesOutNow() async throws {
        try holds()
        try await open()
        try await eventually { heldKeys.count == 2 }
        let words = try heldMatter(Self.heldWords), picker = try heldMatter(Self.heldPicker)
        await words.sendHeld()
        await picker.sendHeld()
        #expect(words.outcome == .sent && picker.outcome == .sent && heldKeys.isEmpty)
        let answer = try #require(sent("/tasks/15/answer").first as? [String: Any]), pick = try #require(sent("/tasks/16/pick").first as? [String: Any])
        #expect(answer["text"] as? String == "The shop, not a person." && answer["when"] as? String == "now")
        #expect(pick["other"] as? [String] == ["Five years, as the law asks."] && pick["when"] == nil)
    }

    @Test func oneThatWentOutMeanwhileIsNotAFailure() async throws {
        try holds()
        try await open()
        try await eventually { heldKeys.count == 2 }
        let matter = try heldMatter(Self.heldWords)
        setup.mac.set { $0.refuses["/tasks/api/tasks/15/take-back"] = "conflict" }
        await matter.change { Issue.record("It went") }
        #expect(matter.outcome == .sent && matter.deed.failure == nil && !heldKeys.contains(Self.heldWords))
    }

    @Test func anAnswerScheduledHereComesBackAsItWas() async throws {
        try holds()
        try await open()
        let matter = try matter(Self.picker)
        matter.choose(1, of: 0)
        let draft = matter.draft
        await matter.send(.morning)
        #expect(matter.outcome?.isHeld == true && matter.draft == .init() && heldKeys.contains(Self.picker))
        #expect((sent("/tasks/13/pick").first as? [String: Any])?["when"] as? String == "morning")
        await matter.change()
        #expect(matter.outcome == nil && matter.draft == draft && !heldKeys.contains(Self.picker))
    }

    @Test func aHeldAnswersPartsAreFoundInItsWords() {
        func ask(_ header: String?, _ multi: Bool, _ labels: String...) -> NeedsItem.Ask.Question {
            .init(question: "Which?", header: header, multi: multi, options: labels.map { .init(label: $0) })
        }
        let one = ask(nil, false, "Cart", "Cart, small"), many = ask("Where", true, "Cart", "Account")
        func read(_ said: String, _ questions: NeedsItem.Ask.Question...) -> Matter.Draft { .init(said, nil, questions) }
        #expect(read("Cart", one) == .init(picks: [0: [0]]))
        #expect(read("Cart, small. On phones", one) == .init(picks: [0: [1]], words: [0: "On phones"]))
        #expect(read("Cartoon", one) == .init(words: [0: "Cartoon"]) && read("Anything") == .init(words: [0: "Anything"]))
        #expect(read("Which?: Cart\nWhere: Cart, Account. Both", one, many) == .init(picks: [0: [0], 1: [0, 1]], words: [1: "Both"]))
        #expect(read("Neither", one, many) == .init(words: [0: "Neither"]))
    }

    /// It doesn't list what it holds.
    private func openOlder() async throws {
        setup.mac.say(at: "/phone/mac") { $0["features"] = [String]() }
        try await open()
        try await eventually { setup.store.mac?.features == [] }
    }

    @Test func anAnswerHeldForTheMorningIsShownUntilItGoesOut() async throws {
        try await openOlder()
        let matter = try matter(Self.question)
        let held = try held(matter.item, until: .now.addingTimeInterval(86_400))
        desk.hold(held)
        #expect(desk.held(on: setup.macs.all).map(\.said) == ["Cart"])
        #expect(desk.held(on: []).isEmpty, "Only of the Macs that are shown")
        let again = NeedsDesk(settings: settings)
        #expect(again.held(on: setup.macs.all).map(\.id) == [held.id], "It's still there when the app opens again")
        let same = again.matter(setup.store, matter.item)
        #expect(same.outcome == .scheduled(held.time) && !same.canTakeBack, "An older Mac doesn't let go of it")
        desk.release(held.id)
        #expect(desk.held(on: setup.macs.all).isEmpty)
    }

    @Test func anAnswerThatWentOutIsNotShownAsHeld() async throws {
        try await openOlder()
        let item = try matter(Self.question).item
        desk.hold(try held(item, until: .now.addingTimeInterval(-120)))
        #expect(desk.held(on: setup.macs.all).isEmpty && settings.data(forKey: "held-answers")?.count ?? 0 > 2)
        await desk.watchHeld()
        #expect(desk.held(on: setup.macs.all).isEmpty)
        #expect(settings.data(forKey: "held-answers").map { String(decoding: $0, as: UTF8.self) } == "[]")
    }

    // MARK: - Each other kind

    @Test func designs() async throws {
        try await open()
        let matter = try matter(Self.design)
        matter.draft.note = " Make the balance bigger "
        await matter.sendBack()
        #expect(matter.outcome == .sentBack && matter.draft.note.isEmpty)
        #expect((sent("/tasks/14/design/changes").first as? [String: Any])?["note"] as? String == "Make the balance bigger")
    }

    @Test func approving() async throws {
        try await open()
        let matter = try matter(Self.design)
        await matter.approve()
        #expect(matter.outcome == .approved && sent("/tasks/14/design/approve").count == 1)
    }

    @Test func todos() async throws {
        try await open()
        let matter = try matter(Self.todo)
        matter.draft.who = "Sam"
        await matter.wait(until: "2027-01-08")
        #expect(matter.outcome == .waiting(on: "Sam"))
        let body = try #require(sent("/tasks/4/owner-answer").first as? [String: Any])
        #expect(body["note"] as? String == "Sam" && body["until"] as? String == "2027-01-08" && body["answer"] as? String == "waiting")
    }

    @Test func todosThatAreDoneOrNotNeeded() async throws {
        try await open()
        let done = try matter(Self.todo)
        await done.markDone()
        #expect(done.outcome == .done && sent("/tasks/4/did").count == 1)
        let other = Matter(setup.store, done.item, desk: desk)
        await confirmation { told in
            await other.close(.notNeeded) { item in
                #expect(item.ref == "H4" && item.how == .notNeeded)
                told()
            }
        }
        #expect(other.outcome == .notNeeded && sent("/tasks/4/owner-answer").count == 1)
    }

    @Test func aTodoThatCantBeDoneLeavesAtOnceAndCanBeUndone() async throws {
        try await open()
        let matter = try matter(Self.todo)
        #expect(matter.item.can.contains(.cantDo) && matter.item.steps?.count == 3)
        var closed: ClosedTodo?
        var others = 0
        desk.didAct = { others += 1 }
        await matter.close(.cantDo) { closed = $0 }
        #expect(!isListed(matter) && others == 0, "What came before can still be undone")
        #expect((sent("/tasks/4/owner-answer").first as? [String: Any])?["answer"] as? String == "cant_do")
        let item = try #require(closed)
        setup.mac.set { $0.refuses["/tasks/api/tasks/4/owner-reopen"] = "failed" }
        await desk.closed.undo(item, on: setup.store)
        let entry = try #require(desk.closed.rows.first)
        #expect(entry.item.ref == "H4" && entry.deed.failure?.act == .reopen, "It says so though its Mac hasn't listed it")
        setup.mac.set { $0.refuses = [:] }
        await entry.deed.again()
        #expect(sent("/tasks/4/owner-reopen").count == 2 && !desk.closed.rows.contains { $0.item.ref == "H4" })
    }

    @Test func anOlderMacCantReopen() async throws {
        try await open()
        var older = try #require(setup.store.mac)
        older.features = []
        try setup.mac.say("mac", "mac", older)
        try await eventually { !setup.store.canReopen }
        desk.closed.follow(setup.macs.all)
        #expect(desk.closed.rows.isEmpty)
        let matter = try matter(Self.todo)
        await matter.close(.notNeeded) { _ in Issue.record("There's no way to undo it") }
        #expect(matter.outcome == .notNeeded && isListed(matter), "It says how it ended first")
    }

    // MARK: - Closed today

    /// The fixtures' were closed on a day long gone.
    private func closeToday(_ item: ClosedTodo) async throws -> ClosedTodo {
        var item = item
        item.at = .now
        let list = try JSONEncoder.phone.encode(Paged(items: [item], total: 1, next: nil))
        setup.mac.set { $0.answers[Target.base + "/phone/needs/closed"] = list }
        setup.mac.say("needs_gone", #"{"key":"k_closed","how":"Closed."}"#)
        return item
    }

    @Test func aClosedTodoIsReopened() async throws {
        try await open()
        try await eventually { desk.closed.list.rows.count == 2 }
        #expect(desk.closed.rows.isEmpty, "Only today's")
        let first = try await closeToday(#require(desk.closed.list.rows.first).item)
        try await eventually { desk.closed.rows.count == 1 }
        let entry = try #require(desk.closed.rows.first)
        #expect(entry.item.how == .cantDo && first.ref == "H8")
        await confirmation { told in await entry.reopen { told() } }
        #expect(desk.closed.rows.isEmpty && sent("/tasks/8/owner-reopen").count == 1)

        // Its Mac lists it under another key than before, and Undo closes that one.
        var item = try matter(Self.todo).item
        item.ref = "H8"
        try setup.mac.say("needs", "item", item)
        try await eventually { desk.items.rows.contains { $0.item.ref == "H8" } }
        await desk.closeAgain(entry.item, on: setup.store)
        let body = try #require(sent("/tasks/8/owner-answer").first as? [String: Any])
        #expect(body["for"] as? String == Self.todo && body["answer"] as? String == "cant_do")
    }

    @Test func oneReopenedSomewhereElseIsNotAFailure() async throws {
        try await open()
        try await eventually { !desk.closed.list.rows.isEmpty }
        _ = try await closeToday(#require(desk.closed.list.rows.first).item)
        try await eventually { !desk.closed.rows.isEmpty }
        let entry = try #require(desk.closed.rows.first)
        setup.mac.set { $0.refuses["/tasks/api/tasks/8/owner-reopen"] = "conflict" }
        await entry.reopen { Issue.record("It wasn't opened from here") }
        #expect(entry.deed.failure == nil && desk.closed.rows.isEmpty)
    }

    @Test func whatStoppedGoesOn() async throws {
        try await open()
        let stage = try matter(Self.stage), failed = try matter(Self.failed), lost = try matter(Self.lost), plan = try matter(Self.plan)
        await stage.carryOn()
        #expect(stage.outcome == .continued && setup.mac.asked("POST", "/goals/5/waves/1/continue").map(\.face) == [false])
        await failed.tryAgain()
        #expect(failed.outcome == .tryingAgain)
        await lost.restart()
        #expect(lost.outcome == .restarted && setup.mac.asked("POST", "/tasks/22/resume").map(\.face) == [true])
        await plan.run()
        #expect(plan.outcome != nil && setup.mac.asked("POST", "/goals/8/run").map(\.face) == [true])
    }

    @Test func aGoalGoesOnWithoutWhatFailed() async throws {
        try await open()
        let failed = try matter(Self.failed), stage = try matter(Self.stage)
        await failed.skip(for: stage.item)
        #expect(failed.outcome == .skipped)
        #expect((sent("/goals/5/waves/1/continue").first as? [String: Any])?["for"] as? String == Self.stage)
    }

    // MARK: - Put off

    @Test func putOffAndBack() async throws {
        try await open()
        let matter = try matter(Self.question)
        await confirmation { told in await matter.putOff(.minutes(60)) { told() } }
        #expect(!isListed(matter))
        #expect((sent("/alerts/task%3AT12/snooze").first as? [String: Any])?["mins"] as? Int == 60)
        await matter.bringBack()
        #expect(isListed(matter))
        await matter.putOff(.back)
        #expect((sent("/alerts/task%3AT12/snooze").last as? [String: Any])?["until"] as? String == "back")
    }

    @Test func untilTheOwnerIsBack() async throws {
        try await open()
        try await eventually { desk.putOff.count == 2 }
        let later = try #require(desk.putOff.first { $0.item.ref == "H7" }?.item.later)
        #expect(Back.line(later, goal: nil) == "Back when you are")
        #expect(later.again == .back, "Undo puts it off the same way")
    }

    @Test func broughtBackTakesItsPlaceAtOnce() async throws {
        try await open()
        let matter = try #require(desk.putOff.first)
        #expect(matter.item.key == Self.later && !isListed(matter))
        await matter.bringBack()
        #expect(!desk.putOff.contains { $0 === matter } && isListed(matter), "Before its Mac lists it again")
        let ordinary = desk.rows.filter { !$0.item.urgent }.map(\.item.at)
        #expect(ordinary == ordinary.sorted())
    }

    /// The phone was away while its Mac put it off.
    @Test func anItemIsAsItsMacListsItNow() async throws {
        try await open()
        let matter = try matter(Self.question)
        var item = matter.item
        item.later = try #require(desk.putOff.first).item.later
        let list = try JSONEncoder.phone.encode(Paged(items: [item], total: 1, next: nil))
        setup.mac.set { $0.answers[Target.base + "/phone/needs?later=1"] = list }
        await desk.refresh()
        #expect(matter.isPutOff && !isListed(matter) && desk.putOff.contains { $0 === matter })
    }

    // MARK: - What goes wrong

    @Test func aListThatCantBeReadIsSaid() async throws {
        setup.mac.set { $0.answers[Target.base + "/phone/needs"] = Data(#"{"items":"none"}"#.utf8) }
        try await setup.connect()
        desk.follow(setup.macs.all)
        try await eventually { !desk.items.unreadable.isEmpty }
        #expect(!desk.items.isLoading, "It doesn't look as if it's still coming")
        setup.mac.set { $0.answers = [:] }
        await desk.refresh()
        #expect(desk.items.unreadable.isEmpty && !desk.rows.isEmpty)
    }

    @Test func aRefusalKeepsTheAnswerAndTriesTheSameAgain() async throws {
        try await open()
        let matter = try matter(Self.question)
        matter.choose(0, of: 0)
        setup.mac.set { $0.refuses["/tasks/api/tasks/12/answer"] = "failed" }
        await matter.send()
        #expect(matter.outcome == nil && matter.deed.failure?.act == .send && matter.answer == "Cart")
        setup.mac.set { $0.refuses = [:] }
        await matter.deed.again()
        #expect(matter.outcome == .sent && matter.deed.failure == nil)
        let bodies = sent("/tasks/12/answer").compactMap { ($0 as? [String: Any])?["request_id"] as? String }
        #expect(bodies.count == 2 && bodies[0] == bodies[1], "The Mac can tell it's the same one")
    }

    @Test func changingTheAnswerForgetsTheFailure() async throws {
        try await open()
        let matter = try matter(Self.question)
        matter.choose(0, of: 0)
        setup.mac.set { $0.refuses["/tasks/api/tasks/12/answer"] = "failed" }
        await matter.send()
        matter.choose(1, of: 0)
        #expect(matter.deed.failure == nil, "Trying again would send what isn't chosen any more")
    }

    @Test func nothingIsAskedOfALostMac() async throws {
        try await open()
        let matter = try matter(Self.question)
        setup.mac.set { $0.answersAt = [] }
        setup.mac.drop()
        try await eventually { setup.store.isGone }
        #expect(matter.isOff)
        #expect(!desk.rows.isEmpty, "What was read stays")
        matter.choose(0, of: 0)
        #expect(matter.answer == "Cart", "It can still be put together")
    }

    // MARK: - Handled somewhere else

    @Test func handledElsewhereSaysSoInPlace() async throws {
        try await open()
        let matter = try matter(Self.question), place = try #require(desk.rows.firstIndex { $0 === matter })
        matter.draft.words[0] = "Half an ans"
        setup.mac.say("needs_gone", #"{"key":"\#(Self.question)","how":"Answered on the Mac."}"#)
        try await eventually { matter.outcome != nil }
        #expect(matter.outcome?.isElsewhere == true && matter.outcome?.words.hasPrefix("Answered on Studio at ") == true)
        #expect(matter.draft.words[0] == "Half an ans", "What was typed isn't thrown away")
        #expect(desk.rows[place] === matter)
        try await eventually { !isListed(matter) }
    }

    @Test func itSaysWhenItWasHandledNotWhenItWasHeard() async throws {
        try await open()
        let matter = try matter(Self.question), at = Date(timeIntervalSince1970: 1_790_000_000)
        setup.mac.say("needs_gone", #"{"key":"\#(Self.question)","how":"Answered on the Mac.","at":"\#(at.ISO8601Format())"}"#)
        try await eventually { matter.outcome != nil }
        #expect(matter.outcome == .elsewhere("Answered on the Mac.", on: "Studio", at: at))
    }

    @Test func anAnswerThatCameTooLateIsNotAFailure() async throws {
        try await open()
        let matter = try matter(Self.question)
        matter.choose(0, of: 0)
        setup.mac.set { $0.refuses["/tasks/api/tasks/12/answer"] = "already_handled" }
        await matter.send()
        #expect(matter.outcome?.isElsewhere == true && matter.deed.failure == nil)
    }

    @Test func itWaitsAgain() async throws {
        try await open()
        let matter = try matter(Self.question)
        setup.mac.say("needs_gone", #"{"key":"\#(Self.question)","how":"Answered on the Mac."}"#)
        try await eventually { matter.outcome != nil }
        try setup.mac.say("needs", "item", matter.item)
        try await eventually { matter.outcome == nil && isListed(matter) }
    }

    @Test func anItemIsFoundByItsKey() async throws {
        try await setup.connect()
        #expect(try await desk.find(Self.design, on: setup.store)?.ref == "T14")
        #expect(try await desk.find(Self.later, on: setup.store)?.ref == "H6", "The put off ones too")
        #expect(try await desk.find("k_gone", on: setup.store) == nil)
    }

    // MARK: - Handled for you

    @Test func aHandledQuestionIsPulledBack() async throws {
        try await open()
        let entry = try #require(desk.handled.rows.first)
        #expect(entry.item.canPull && !entry.isPulled)
        setup.mac.set { $0.refuses["/tasks/api/handled/40/pull-back"] = "failed" }
        await entry.pullBack()
        #expect(!entry.isPulled && entry.deed.failure?.act == .pullBack)
        setup.mac.set { $0.refuses = [:] }
        await entry.deed.again()
        #expect(entry.isPulled && desk.handled.rows.first === entry, "It stays, to say where it went")
    }
}
