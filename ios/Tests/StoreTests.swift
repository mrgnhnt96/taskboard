import Foundation
import Testing
@testable import Taskboard

/// What the app does with a Mac: asking, listing, saving, and several of them at once.
@MainActor
struct StoreTests {
    // MARK: - Asking

    @Test func nothingIsKeptToSendLater() async throws {
        let mac = StandInMac(answersAt: [])
        let setup = try Setup(mac, around: StandInSurroundings(onLocalNetwork: false), addresses: .init(local: StandInMac.local))
        let action = Action.pause("G3")
        await #expect(throws: MacError.unreachable(.away), "An answer from the lock screen has no stream to go by") {
            try await setup.store.perform(action)
        }
        setup.macs.foreground()
        await #expect(throws: MacError.unreachable(.away)) { try await setup.store.perform(action) }
        mac.set { $0.answersAt = [StandInMac.local] }
        setup.around.move(onLocalNetwork: true)
        try await eventually { setup.store.isConnected }
        try await Task.sleep(for: .milliseconds(200))
        #expect(mac.asked.allSatisfy { $0.method == "GET" })
        _ = try await setup.store.perform(action)
        #expect(mac.asked("POST", "/goals/3").count == 1)
    }

    @Test func aLostAnswerIsNotSentAgain() async throws {
        let setup = try Setup()
        try await setup.connect()
        let action = Action.pause("G3")
        setup.mac.set { $0.losesAnswers = true }
        await #expect(throws: MacError.lost) { try await setup.store.perform(action) }
        #expect(setup.mac.asked("POST", "/goals/3").count == 1)
        // The owner tries again: it's the same request, newly signed.
        setup.mac.set { $0.losesAnswers = false }
        _ = try await setup.store.perform(action)
        let sent = setup.mac.asked("POST", "/goals/3")
        #expect(sent.count == 2 && sent[0].body == sent[1].body)
        #expect(sent[0].headers["X-Phone-Nonce"] != sent[1].headers["X-Phone-Nonce"])
    }

    @Test func aClockThatIsOff() async throws {
        let setup = try Setup()
        setup.mac.set { $0.ahead = 300_000 }
        try await setup.connect()
        let asked = setup.mac.asked.count
        _ = try await setup.store.perform(Action.pause("G3"))
        #expect(setup.mac.asked.count == asked + 1, "It knows the Mac's clock by now")
    }

    @Test func faceIdWhenTheMacAsksForIt() async throws {
        let setup = try Setup()
        try await setup.connect()
        _ = try await setup.store.perform(Action.run("G8"))
        #expect(setup.mac.asked("POST", "/goals/8/run").map(\.face) == [true])
        _ = try await setup.store.perform(Action.pause("G3"))
        #expect(setup.mac.asked("POST", "/goals/3").map(\.face) == [false])
        // The item said no Face ID, and it changed since.
        _ = try await setup.store.perform(Action<Done>(Target.path("goals", "3"), ["paused": .flag(false)]))
        #expect(setup.mac.asked("POST", "/goals/3").map(\.face) == [false, false, true])
    }

    @Test func leavesABusyMacAlone() async throws {
        let setup = try Setup()
        try await setup.connect()
        setup.mac.set { $0.refuses["/tasks/api/phone/me"] = "slow_down" }
        for _ in 0..<3 {
            await #expect { try await setup.store.read(.me) } throws: { error in
                if case let .refused(refusal) = error as? MacError { refusal.code == .slowDown } else { false }
            }
        }
        #expect(setup.mac.asked("GET", "/phone/me").count == 1)
    }

    @Test func anAnswerFromAnotherMac() async throws {
        let client = MacClient(mac: "mac_Jt4kVb2NxE8s", phone: StandInMac.phone, keys: StandInKeys.pair, wire: StandInMac())
        await #expect(throws: MacClient.Failure.mac(.unreadable)) { try await client.send(Read<Mac>.mac.call, to: StandInMac.local) }
    }

    // MARK: - Removed on the Mac

    @Test(arguments: [true, false])
    func removedOnTheMac(whileConnected: Bool) async throws {
        let setup = try Setup()
        if whileConnected {
            try await setup.connect()
            setup.mac.say("removed", "{}")
        } else {
            setup.mac.set { $0.isPaired = false }
            setup.macs.foreground()
        }
        try await eventually { setup.store.state == .pairAgain }
        #expect(setup.world.copies.names(in: setup.mac.id).isEmpty)
        // It stays listed, so it can be connected again, and asks nothing of the Mac until then.
        let macs = Macs(world: setup.world), asked = setup.mac.asked.count
        #expect(macs.all.map(\.state) == [.pairAgain] && macs.all[0].name == "Studio")
        macs.foreground()
        try await Task.sleep(for: .milliseconds(100))
        #expect(setup.mac.asked.count == asked)

        setup.mac.set { $0.isPaired = true }
        try macs.add(setup.mac.record, keys: StandInKeys.pair)
        try await eventually { macs.all.count == 1 && macs.all[0].isConnected }
    }

    // MARK: - The saved copy

    @Test func opensWithWhatWasLastShown() async throws {
        let setup = try Setup()
        try await setup.connect()
        let goals = setup.store.goals(.running), goal = setup.store.goal("G3"), needs = setup.store.needs()
        try await eventually { goals.isLoaded && goal.value != nil && needs.isLoaded }
        var row = goals.rows[0]
        row.name = "Gift cards, renamed"
        try setup.mac.say("goal", "goal", row)
        try await eventually { goals.rows[0].name == row.name }
        setup.macs.background()

        // The app is opened again where the Mac can't be reached.
        setup.mac.set { $0.answersAt = [] }
        let store = Macs(world: setup.world).all[0]
        #expect(store.mac == setup.store.mac && store.name == "Studio")
        #expect(store.goals(.running).rows == goals.rows)
        #expect(store.goal("G3").value?.row == goal.value?.row)
        #expect(store.needs().rows == needs.rows && store.needs().total == needs.total)
        #expect(!store.goals(.finished).isLoaded, "Never seen isn't the same as empty")
    }

    /// The app may be closed at any moment, without a word.
    @Test func whatIsGoneIsNotSaved() async throws {
        let setup = try Setup()
        try await setup.connect()
        let needs = setup.store.needs()
        try await eventually { needs.isLoaded }
        let first = needs.rows[0]
        setup.mac.say("needs_gone", "{\"key\":\"\(first.key)\",\"how\":\"answered\"}")
        try await eventually { !needs.rows.contains(first) }
        let saved = Macs(world: setup.world).all[0].needs()
        #expect(saved.isLoaded && saved.rows == needs.rows)
    }

    @Test func keepsOnlySoManyPages() {
        let files = Files(folder: .temporaryDirectory.appending(path: UUID().uuidString))
        let copy = SavedCopy(mac: "mac_a", files: files), other = SavedCopy(mac: "mac_b", files: files)
        for page in 0..<305 { copy.write(Data("\(page)".utf8), for: "/\(page)") }
        other.write(Data("b".utf8), for: "/0")
        copy.prune()
        #expect(files.names(in: "mac_a").count == 300)
        #expect(copy.read("/304") == Data("304".utf8))
        copy.clear()
        #expect(files.names(in: "mac_a").isEmpty && other.read("/0") == Data("b".utf8))
    }

    @Test func aPageThatIsGone() async throws {
        let setup = try Setup()
        try await setup.connect()
        let task = setup.store.task("T11")
        try await eventually { task.value != nil }
        setup.mac.set { $0.refuses["/tasks/api/phone/tasks/11"] = "not_found" }
        setup.mac.say("task_gone", "{\"ref\":\"T11\"}")
        try await eventually { task.value == nil }
        #expect(setup.store.saved.read(Read<BoardTask>.task("T11").target) == nil)
    }

    // MARK: - Lists

    @Test func rowsFollowTheEvents() async throws {
        let setup = try Setup()
        try await setup.connect()
        let running = setup.store.goals(.running), ready = setup.store.goals(.ready)
        try await eventually { running.isLoaded && ready.isLoaded }
        #expect(running.rows.map(\.ref) == ["G3"] && running.total == 2 && running.hasMore)
        // The last row that's loaded stays when it changes, with more to come after it.
        var only = running.rows[0]
        only.name = "Gift cards, renamed"
        try setup.mac.say("goal", "goal", only)
        try await eventually { running.rows == [only] }
        #expect(running.total == 2 && running.hasMore)
        await running.more()
        #expect(running.rows.count == 2 && !running.hasMore)
        let reads = setup.mac.asked("GET", "/phone/goals").count

        var goal = running.rows[1]
        goal.updatedAt = Date(timeIntervalSince1970: 1_800_000_000)
        try setup.mac.say("goal", "goal", goal)
        try await eventually("The one that changed last goes first") { running.rows.first == goal }
        #expect(running.total == 2)

        goal.state = .ready
        try setup.mac.say("goal", "goal", goal)
        try await eventually { running.rows.map(\.ref) == ["G3"] && ready.rows == [goal] }
        #expect(running.total == 1 && ready.total == 1)
        setup.mac.say("goal_gone", "{\"ref\":\"\(goal.ref)\"}")
        try await eventually { ready.rows.isEmpty && ready.total == 0 }
        #expect(setup.mac.asked("GET", "/phone/goals").count == reads)
    }

    /// The order of what waits is the Mac's, so a new item means another read, and one that's gone doesn't.
    @Test func whatWaitsKeepsTheMacsOrder() async throws {
        let setup = try Setup()
        try await setup.connect()
        let needs = setup.store.needs()
        try await eventually { needs.isLoaded }
        let first = needs.rows[0], count = needs.total
        setup.mac.say("needs_gone", "{\"key\":\"\(first.key)\",\"how\":\"answered\"}")
        try await eventually { needs.total == count - 1 && !needs.rows.contains(first) }
        #expect(setup.mac.asked("GET", "/phone/needs").count == 1)
        try setup.mac.say("needs", "item", first)
        try await eventually { needs.rows.first == first }
        #expect(setup.mac.asked("GET", "/phone/needs").count == 2)
    }

    // MARK: - Several Macs

    @Test func sideBySide() async throws {
        let studio = StandInMac(), laptop = StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")
        let world = World.standIn([studio, laptop], pace: .quick), macs = Macs(world: world)
        for mac in [studio, laptop] { try macs.add(mac.record, keys: StandInKeys.pair) }
        macs.foreground()
        try await eventually { macs.all.allSatisfy { $0.isConnected && $0.mac != nil } }
        #expect(macs.all.map(\.name) == ["Studio", "Laptop"])

        let lists = macs.all.map { $0.goals(.running) }
        try await eventually { lists.allSatisfy(\.isLoaded) }
        var goal = lists[1].rows[0]
        goal.name = "On the laptop"
        try laptop.say("goal", "goal", goal)
        try await eventually { lists[1].rows[0] == goal }
        #expect(lists[0].rows[0].name == "Gift cards")

        // One going away leaves the other as it is.
        laptop.set { $0.answersAt = [] }
        laptop.drop()
        try await eventually { !macs.all[1].isConnected }
        #expect(macs.all[0].isConnected && studio.streams.count == 1)
        #expect(Macs(world: world).all.map(\.id) == [studio.id, laptop.id])

        macs.forget(laptop.id)
        #expect(macs.all.map(\.id) == [studio.id] && Macs(world: world).all.map(\.id) == [studio.id])
        #expect(world.copies.names(in: laptop.id).isEmpty && !world.copies.names(in: studio.id).isEmpty)
    }
}
