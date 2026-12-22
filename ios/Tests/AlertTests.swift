import Foundation
import Testing
import UserNotifications
@testable import Taskboard

@MainActor
struct AlertTests {
    private static let question = "k_Vb81nXw2RkCq"

    /// A push from the fixtures, as iOS hands it over.
    private static func alert(_ name: String, of mac: String = StandInMac.id) throws -> Alert {
        let push = try #require(Fixtures.objects("pushes").first { $0["name"] as? String == name })
        let payload = push["payload"] as! [String: Any], headers = push["headers"] as! [String: String]
        let aps = payload["aps"] as! [String: Any], words = aps["alert"] as! [String: String]
        var pushed = try #require(Pushed(payload))
        pushed.mac = mac
        return Alert(
            id: headers["apns-collapse-id"]!, title: words["title"]!, subtitle: words["subtitle"] ?? "", body: words["body"]!,
            category: aps["category"] as! String, thread: aps["thread-id"] as! String, pushed: pushed
        )
    }

    /// The app started by a notification: nothing is connected.
    @MainActor
    private struct Desk {
        let setup: Setup
        let centre = StandInCentre()
        let settings = UserDefaults(suiteName: "test-\(UUID().uuidString)")!
        let frame: Frame
        let notifications: Notifications
        var mac: StandInMac { setup.mac }

        init(_ setup: Setup) {
            self.setup = setup
            frame = Frame(setup.macs, settings: settings)
            notifications = Notifications(frame, centre: centre, settings: settings, environment: .sandbox)
        }

        init() throws { self.init(try Setup()) }

        func body(_ path: String) throws -> [String: Any]? {
            let sent = mac.asked("POST", path)
            guard let body = sent.last?.body else { return nil }
            var fields = try #require(try JSONSerialization.jsonObject(with: body) as? [String: Any])
            fields["request_id"] = nil
            return fields
        }
    }

    // MARK: - What a push says

    @Test func readsEveryPush() throws {
        let known = Dictionary(uniqueKeysWithValues: AlertButtons.fixed.map { ($0.identifier, $0.actions) })
        var alerts = 0
        for push in Fixtures.objects("pushes") {
            let payload = push["payload"] as! [String: Any], name = push["name"] as! String
            guard name.hasPrefix("withdraw") == false else {
                #expect(TakenBack(payload) != nil && Pushed(payload) == nil, "\(name)")
                continue
            }
            alerts += 1
            let alert = try Self.alert(name)
            #expect(TakenBack(payload) == nil && alert.pushed.what != .unknown, "\(name)")
            // An alert the app posts itself carries the same.
            #expect(Pushed(alert.pushed.userInfo) == alert.pushed, "\(name)")
            let actions = try #require(known[alert.category], "\(name)")
            let options = actions.filter { $0.identifier != AlertButtons.reply }
            #expect(options.count == (alert.category.hasSuffix(".open") ? 0 : alert.pushed.ask?.options.count ?? 0), "\(name)")
            #expect(actions.contains { $0.identifier == AlertButtons.reply } == (alert.pushed.ask?.picker == false && !alert.category.hasSuffix(".open")), "\(name)")
        }
        #expect(alerts > 0)
    }

    @Test func nothingIsSentFromALockedPhone() {
        let actions = AlertButtons.fixed.flatMap(\.actions)
        // Opening the app unlocks it too.
        #expect(!actions.isEmpty && actions.allSatisfy { $0.options.contains(.authenticationRequired) || $0.identifier == AlertButtons.question })
    }

    /// A push as the extension gets it.
    private static func content(_ name: String, options: [String]? = nil) throws -> UNMutableNotificationContent {
        let push = try #require(Fixtures.objects("pushes").first { $0["name"] as? String == name })
        var payload = push["payload"] as! [String: Any]
        let aps = payload["aps"] as! [String: Any], words = aps["alert"] as! [String: String]
        let content = UNMutableNotificationContent()
        (content.title, content.body, content.categoryIdentifier) = (words["title"]!, words["body"]!, aps["category"] as! String)
        if let options {
            var tb = payload["tb"] as! [String: Any], ask = tb["ask"] as! [String: Any]
            ask["options"] = options
            tb["ask"] = ask
            payload["tb"] = tb
            content.body = "Which?\nwebapp" + options.enumerated().map { "\n\($0 + 1). \($1)" }.joined()
        }
        content.userInfo = payload
        return content
    }

    @Test func theButtonsSayTheAnswers() throws {
        let asked = try #require(WordedAlert(Self.content("question: two options")))
        #expect(asked.category.actions.map(\.title) == ["Cart", "Account", "Reply…"])
        #expect(asked.category.actions.map(\.identifier) == ["tb.option.0", "tb.option.1", "tb.reply"])
        #expect(asked.category.actions.allSatisfy { $0.options.contains(.authenticationRequired) })
        #expect(asked.content.body == "Which page should it link from?\nwebapp" && asked.content.title == "Question")
        #expect(asked.content.categoryIdentifier == asked.category.identifier && Pushed(asked.content.userInfo) != nil)

        let pick = try #require(WordedAlert(Self.content("pick: three options")))
        #expect(pick.category.actions.map(\.title) == ["Green", "Gold", "Black"])
        #expect(pick.category.identifier != asked.category.identifier, "Each question has its own words")
    }

    @Test func aLongAnswerIsAlsoInTheText() throws {
        let long = "Keep both pages and send people to the newer one"
        let content = try Self.content("question: two options", options: ["Cart", long])
        let worded = try #require(WordedAlert(content))
        #expect(worded.category.actions.map(\.title) == ["Cart", long, "Reply…"] && worded.content.body == content.body)
    }

    @Test(arguments: ["question: no options", "question: opens in the app", "approve: design", "finished: goal"])
    func whatHasNoAnswersToPickStaysAsItIs(name: String) throws {
        #expect(try WordedAlert(Self.content(name)) == nil)
    }

    @Test func aKindItDoesNotKnow() {
        let tb: [String: Any] = ["v": 1, "mac": "mac_a", "kind": "weather", "what": "rain", "key": "k_1"]
        #expect(Pushed(["tb": tb]) == nil && Pushed([:]) == nil && Pushed(["tb": "words"]) == nil)
    }

    @Test(arguments: [
        ("question: two options", Place.Spot.needs("k_Vb81nXw2RkCq"), TabPlace.needs), ("approve: design", .needs("k_Lw0eRr5Jm8Na"), .needs),
        ("approve: stage", .needs("k_h9UkMe1WsY7o"), .needs), ("approve: plan", .goal("G8"), .goals), ("broken: task", .needs("k_P2jXn8Ga4VtC"), .needs),
        ("broken: release", .release("R9"), .releases), ("broken: plan", .goalPlan(7), .goals), ("broken: planned, but it didn't run", .goal("G9"), .goals),
        ("broken: urgent", .needs("k_oR1vJx4TgA8p"), .needs), ("idle: idle", .readyGoals, .goals), ("finished: goal", .goal("G2"), .goals),
    ])
    func whatATapOpens(name: String, spot: Place.Spot, tab: TabPlace) throws {
        let place = try Self.alert(name).place
        #expect(place.spot == spot && place.tab == tab && place.mac == StandInMac.id)
    }

    // MARK: - Opening

    @Test func opensOverWhatWasOpen() throws {
        let desk = try Desk(), other = StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")
        try desk.setup.macs.add(other.record, keys: StandInKeys.pair)
        desk.frame.show(only: desk.setup.macs[other.id])
        desk.frame.isMenuOpen = true
        desk.frame.paths[.goals] = .init(["G3"])
        desk.notifications.open(try Self.alert("finished: goal"))
        #expect(desk.frame.tab == .goals && desk.frame.paths[.goals]?.count == 1 && !desk.frame.isMenuOpen)
        #expect(desk.frame.only?.id == StandInMac.id, "It isn't hidden by the filter")
        desk.notifications.open(try Self.alert("question: two options", of: "mac_gone"))
        #expect(desk.frame.tab == .goals, "A Mac that isn't here any more has nothing to open")
    }

    // MARK: - Answering

    @Test func anOptionIsSentAsItsLabel() async throws {
        let desk = try Desk(), alert = try Self.alert("question: two options")
        await desk.notifications.answer(alert, .option(1))
        #expect(plain(try #require(try desk.body("/tasks/12/answer"))) == plain(["for": Self.question, "text": "Account", "when": "now"]))
        #expect(desk.centre.posted.isEmpty && desk.mac.streams.isEmpty)
        #expect(desk.centre.badges.last == 10, "Nothing else says how many wait now")
        #expect(desk.centre.held == 1 && desk.centre.released == 1)
    }

    @Test func aTypedReply() async throws {
        let desk = try Desk()
        await desk.notifications.answer(try Self.alert("question: no options"), .words("Gift cards"))
        #expect(try desk.body("/tasks/17/answer")?["text"] as? String == "Gift cards")
    }

    @Test func aPickerTakesTheChoice() async throws {
        let desk = try Desk(), alert = try Self.alert("pick: two options")
        await desk.notifications.answer(alert, .option(1))
        #expect(plain(try #require(try desk.body("/tasks/13/pick"))) == plain(["for": "k_c4TzY7uPq1Hs", "answers": [[1]]]))
        #expect(desk.centre.posted.isEmpty)
    }

    @Test func whatWasDone() {
        #expect(Reply(action: "tb.option.2", words: nil) == .option(2) && Reply(action: "tb.reply", words: "Yes") == .words("Yes"))
        #expect(Reply(action: UNNotificationDefaultActionIdentifier, words: nil) == nil)
        #expect(Reply(action: UNNotificationDismissActionIdentifier, words: nil) == nil)
    }

    @Test func oneThatCannotReachTheMacIsToldOfAndForgotten() async throws {
        let around = StandInSurroundings(onLocalNetwork: false)
        let desk = Desk(try Setup(StandInMac(answersAt: []), around: around, addresses: .init(local: StandInMac.local)))
        let alert = try Self.alert("question: two options")
        await desk.notifications.answer(alert, .option(0))
        let said = try #require(desk.centre.posted.first)
        #expect(said.title == "Answer not sent" && said.category == AlertButtons.unsent)
        #expect(said.body == "Which page should it link from?\n“Cart” didn’t reach Studio. You’re away from its network.")
        // It can be opened and taken back like the first one, and keeps the answer through iOS.
        #expect(said.pushed.key == alert.pushed.key && said.place.spot == alert.place.spot && said.thread == alert.thread)
        let unsent = try #require(Pushed(said.pushed.userInfo)?.unsent)
        #expect(unsent == .option(0))
        #expect(desk.centre.released == 1)

        desk.mac.set { $0.answersAt = [StandInMac.local] }
        around.move(onLocalNetwork: true)
        try await desk.setup.connect()
        try await Task.sleep(for: .milliseconds(200))
        #expect(desk.mac.asked.allSatisfy { $0.method == "GET" }, "It isn't kept for later")
        await desk.notifications.answer(said, unsent)
        #expect(try desk.body("/tasks/12/answer")?["text"] as? String == "Cart")
    }

    @Test func aLostConnection() async throws {
        let desk = try Desk()
        try await desk.setup.connect()
        desk.mac.set { $0.losesAnswers = true }
        await desk.notifications.answer(try Self.alert("question: two options"), .option(0))
        let sent = desk.mac.asked("POST", "/tasks/12/answer")
        #expect(sent.count == 2 && sent[0].body == sent[1].body, "The same answer, which the Mac takes once")
        #expect(desk.centre.posted.first?.title == "Answer may not have arrived")
    }

    @Test func answeredOnTheMacMeanwhile() async throws {
        let desk = try Desk()
        desk.mac.set { $0.refuses["/tasks/api/tasks/12/answer"] = "already_handled" }
        await desk.notifications.answer(try Self.alert("question: two options"), .option(0))
        let said = try #require(desk.centre.posted.first)
        #expect(said.body == "Which page should it link from?\nYou answered this on the Mac at 2:05 PM." && said.category.isEmpty)
    }

    @Test func theMacRemovedThisPhone() async throws {
        let desk = try Desk()
        desk.mac.set { $0.isPaired = false }
        await desk.notifications.answer(try Self.alert("question: two options"), .option(0))
        let said = try #require(desk.centre.posted.first)
        #expect(said.body == "Which page should it link from?\n“Cart” didn’t reach Studio. This iPhone isn’t connected to it any more." && said.category.isEmpty)
    }

    @Test func iOSEndsTheTime() async throws {
        let desk = Desk(try Setup(StandInMac(answersAt: [])))
        desk.mac.set { $0.silentAt = [StandInMac.local, StandInMac.away] }
        let alert = try Self.alert("question: two options")
        let answering = Task { await desk.notifications.answer(alert, .option(0)) }
        try await eventually { desk.centre.held == 1 }
        desk.centre.expire()
        await answering.value
        #expect(desk.centre.posted.count == 1 && desk.centre.released == 1)
    }

    // MARK: - Taking back

    @Test func handledSomewhereElse() async throws {
        let desk = try Desk()
        desk.centre.shown = [try Self.alert("question: two options"), try Self.alert("approve: design"), try Self.alert("question: two options", of: "mac_other")]
        let push = try #require(Fixtures.objects("pushes").first { $0["name"] as? String == "withdraw one" }?["payload"] as? [String: Any])
        await desk.notifications.pushed(try #require(TakenBack(push)))
        #expect(desk.centre.shown.map(\.pushed.key) == ["k_Lw0eRr5Jm8Na", Self.question])
        #expect(desk.centre.badges.last == 10)
    }

    /// iOS doesn't deliver every background push.
    @Test func whatNoLongerWaitsGoesOnConnecting() async throws {
        let desk = try Desk()
        desk.centre.shown = try [
            "question: two options", "question: no options", "approve: plan", "broken: task", "broken: release", "broken: plan",
            "broken: planned, but it didn't run", "idle: idle", "finished: goal",
        ].map { try Self.alert($0) } + [try Self.alert("question: no options", of: "mac_other")]
        desk.notifications.start()
        try await desk.setup.connect()
        try await eventually { desk.centre.shown.count == 8 }
        let left = desk.centre.shown.map(\.pushed)
        #expect(!left.contains { $0.mac == StandInMac.id && $0.key == "k_Ne3sWq7LbX5c" } && left.contains { $0.mac == "mac_other" })
        #expect(!left.contains { $0.key == "k_Rd6Pz1VcT9aE" })

        desk.mac.say("needs_gone", #"{"key":"\#(Self.question)","how":"Answered on the Mac."}"#)
        try await eventually { desk.centre.shown.count == 7 }
    }

    @Test func aListThatCannotBeReadTakesNothingBack() async throws {
        let desk = try Desk()
        desk.mac.set { $0.refuses["/tasks/api/phone/needs"] = "slow_down" }
        desk.centre.shown = [try Self.alert("question: no options")]
        desk.notifications.start()
        try await desk.setup.connect()
        try await eventually { !desk.mac.asked("GET", "/phone/needs").isEmpty }
        try await Task.sleep(for: .milliseconds(50))
        #expect(desk.centre.shown.count == 1)
    }

    // MARK: - The badge and the token

    @Test func theBadgeCountsEveryMac() async throws {
        let mac = StandInMac(), laptop = StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")
        let macs = Macs(world: .standIn([mac, laptop], pace: .quick)), centre = StandInCentre()
        let notifications = Notifications(Frame(macs), centre: centre)
        notifications.start()
        for one in [mac, laptop] { try macs.add(one.record, keys: StandInKeys.pair) }
        #expect(macs.needs == nil && centre.badges.isEmpty, "Not known isn't none")
        macs.foreground()
        try await eventually { centre.badges.last == 20 }
        macs.forget(laptop.id)
        try await eventually { centre.badges.last == 10 }
    }

    @Test func eachMacGetsTheTokenOnce() async throws {
        let desk = try Desk(), laptop = StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")
        func sent() -> Int { desk.mac.asked("POST", "/phone/push").count }
        desk.notifications.start()
        try await desk.setup.connect()
        desk.notifications.took(Data([0x0A, 0xFF]))
        try await eventually { sent() == 1 }
        #expect(plain(try #require(try desk.body("/phone/push"))) == plain(["token": "0aff", "environment": "sandbox"]))
        desk.notifications.took(Data([0x0A, 0xFF]))
        desk.mac.drop()
        try await eventually { desk.mac.streams.count == 2 && desk.setup.store.isConnected }
        try await Task.sleep(for: .milliseconds(100))
        #expect(sent() == 1)
        desk.notifications.took(Data([0x0B]))
        try await eventually { sent() == 2 }
        #expect(laptop.asked.isEmpty)
    }

    @Test func aTokenTheMacDidNotTakeIsSentAgain() async throws {
        let desk = try Desk()
        desk.mac.set { $0.refuses["/tasks/api/phone/push"] = "conflict" }
        desk.notifications.start()
        try await desk.setup.connect()
        desk.notifications.took(Data([1]))
        try await eventually { desk.mac.asked("POST", "/phone/push").count == 1 }
        desk.mac.set { $0.refuses = [:] }
        desk.mac.drop()
        try await eventually { desk.mac.asked("POST", "/phone/push").count == 2 }
    }

    @Test func registersOnlyOnceAllowed() async throws {
        let desk = try Desk()
        await desk.notifications.check()
        #expect(desk.notifications.permission == .unasked && desk.centre.registered == 0 && desk.centre.asked == 0)
        await desk.notifications.turnOn()
        #expect(desk.notifications.permission == .allowed && desk.centre.registered == 1 && desk.centre.asked == 1)
    }

    // MARK: - Started while the phone is locked

    @Test func theMacsAreReadOnceItIsUnlocked() async throws {
        let setup = try Setup(), file = setup.world.records.folder.appending(path: "macs.json").path
        let before = try Data(contentsOf: URL(filePath: file))
        try FileManager.default.setAttributes([.posixPermissions: 0], ofItemAtPath: file)
        let macs = Macs(world: setup.world), frame = Frame(macs), centre = StandInCentre()
        let notifications = Notifications(frame, centre: centre)
        #expect(macs.isLocked && frame.connecting == nil, "It isn't a phone without a Mac")
        #expect(throws: MacError.locked) { try macs.add(setup.mac.record, keys: StandInKeys.pair) }
        // Taking back needs nothing that's locked.
        let alert = try Self.alert("question: two options")
        centre.shown = [alert]
        let push = try #require(Fixtures.objects("pushes").first { $0["name"] as? String == "withdraw one" }?["payload"] as? [String: Any])
        await notifications.pushed(try #require(TakenBack(push)))
        #expect(centre.shown.isEmpty && centre.badges.isEmpty)

        try FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: file)
        #expect(try Data(contentsOf: URL(filePath: file)) == before)
        await notifications.answer(alert, .option(0))
        #expect(macs.all.map(\.id) == [setup.mac.id] && setup.mac.asked("POST", "/tasks/12/answer").count == 1)
    }
}

/// iOS's side, kept in memory.
@MainActor
private final class StandInCentre: AlertCentre {
    var shown: [Alert] = []
    var state = AlertPermission.unasked
    private(set) var posted: [Alert] = []
    private(set) var badges: [Int] = []
    private(set) var registered = 0, asked = 0, held = 0, released = 0
    private var expired: (@MainActor () -> Void)?

    func permission() async -> AlertPermission { state }
    func ask() async {
        asked += 1
        state = .allowed
    }
    func register() { registered += 1 }
    func delivered() async -> [Alert] { shown }
    func remove(_ ids: [String]) { shown.removeAll { ids.contains($0.id) && $0.pushed.mac == StandInMac.id } }
    func post(_ alert: Alert) async { posted.append(alert) }
    func badge(_ count: Int) { badges.append(count) }
    func hold(_ expired: @escaping @MainActor () -> Void) -> @MainActor () -> Void {
        held += 1
        self.expired = expired
        return { [weak self] in self?.released += 1 }
    }
    func expire() { expired?() }
}
