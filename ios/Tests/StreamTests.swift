import Foundation
import Testing
@testable import Taskboard

@MainActor
struct StreamTests {
    struct Script: Decodable, CustomTestStringConvertible, Sendable {
        var name: String
        var lastEventId: String?
        var raw: String
        var testDescription: String { name }
        static let all = try! JSONDecoder.phone.decode([Script].self, from: Fixtures.data("stream"))
    }

    @Test func rawEvents() throws {
        for script in Fixtures.objects("stream") {
            let raw = Data(Fixtures.text(script, "raw").utf8), events = script["events"] as! [[String: Any]]
            for size in [1, 7, raw.count] {
                var lines = EventLines()
                let read = stride(from: 0, to: raw.count, by: size).flatMap { lines.read(raw[$0..<min($0 + size, raw.count)]) }
                #expect(read.map(\.id) == events.map { $0["id"] as? String })
                #expect(read.map(\.event) == events.map { Fixtures.text($0, "event") })
                for (one, event) in zip(read, events) { #expect(try plain(Data(one.data.utf8)) == plain(event["data"]!)) }
            }
        }
    }

    @Test func oddLines() {
        var lines = EventLines()
        let read = lines.read(Data(": keepalive\n\nid: 1\n\nevent: a\r\ndata: {\r\ndata: }\r\n\r\ndata:x\n\nevent: b\ndata: cut".utf8))
        #expect(read == [RawEvent(id: nil, event: "a", data: "{\n}"), RawEvent(id: nil, event: "message", data: "x")])
    }

    /// The fixtures one after the other, as one phone would live them: each stream carries on from the last id.
    @Test func everyScript() async throws {
        let setup = try Setup(), mac = setup.mac
        mac.set { $0.opening = Script.all[0].raw }
        let client = MacClient(mac: mac.id, phone: StandInMac.phone, keys: StandInKeys.pair, wire: mac)
        let link = MacLink(client: client, cert: mac.cert, addresses: mac.record.addresses, surroundings: setup.around, pace: .quick)
        var got: [MacEvent] = []
        link.onEvent = { got.append($0) }
        link.start()
        for (place, script) in Script.all.enumerated() {
            var lines = EventLines()
            let known = try lines.read(Data(script.raw.utf8)).compactMap { try MacEvent($0) }
            try await eventually("\(script.name)") { got.count >= known.count }
            #expect(got == known, "\(script.name)")
            #expect(mac.streams.last?.headers["Last-Event-ID"] == script.lastEventId, "\(script.name)")
            got = []
            guard place + 1 < Script.all.count else { break }
            mac.set { $0.opening = Script.all[place + 1].raw }
            mac.drop()
        }
        #expect(link.state == .unpaired)
    }

    @Test func dropAndReplay() async throws {
        let setup = try Setup(), tasks = setup.store.tasks(goal: "G3")
        try await setup.connect()
        try await eventually { tasks.isLoaded }
        #expect(setup.store.state == .link(.connected(.saved)))
        #expect(setup.mac.streams.map { $0.headers["Last-Event-ID"] } == [nil])

        var task = tasks.rows[0]
        task.title = "Before"
        try setup.mac.say("task", "task", task)
        try await eventually { tasks.rows[0].title == "Before" }
        setup.mac.drop()
        task.title = "Meanwhile"
        try setup.mac.say("task", "task", task)
        try await eventually { tasks.rows[0].title == "Meanwhile" }
        #expect(setup.mac.streams.map { $0.headers["Last-Event-ID"] } == [nil, "stand-in-1"])
        // The events said it all.
        #expect(setup.mac.asked("GET", "/phone/tasks").count == 1)
    }

    @Test func readsAgainAfterARestart() async throws {
        let setup = try Setup(), tasks = setup.store.tasks(goal: "G3")
        try await setup.connect()
        try await eventually { tasks.isLoaded }
        let first = tasks.rows[0]
        var task = first
        task.title = "Gone with the restart"
        try setup.mac.say("task", "task", task)
        try await eventually { tasks.rows[0] == task }
        setup.mac.restart()
        try await eventually { tasks.rows[0] == first }
        #expect(setup.mac.asked("GET", "/phone/tasks").count == 2)
    }

    @Test func readsAgainWhenTheFirstStreamSaidNothingToCarryOnFrom() async throws {
        let setup = try Setup(), tasks = setup.store.tasks(goal: "G3")
        try await setup.connect()
        try await eventually { tasks.isLoaded }
        setup.mac.drop()
        try await eventually { setup.mac.asked("GET", "/phone/tasks").count == 2 }
        #expect(setup.mac.streams.count == 2)
    }

    // MARK: - Moving between networks

    @Test func localFirst() async throws {
        let setup = try Setup()
        try await setup.connect()
        #expect(setup.store.state == .link(.connected(.saved)))
        #expect(setup.mac.asked.allSatisfy { $0.address == StandInMac.local })
    }

    @Test func leavesHomeAndComesBack() async throws {
        let setup = try Setup()
        try await setup.connect()
        setup.mac.say("handled", "{\"project\":\"webapp\"}")
        // Out of the door: the local address doesn't answer any more, and nothing says so.
        setup.mac.set {
            $0.answersAt = [StandInMac.away]
            $0.silentAt = [StandInMac.local]
        }
        setup.around.move(onLocalNetwork: false)
        try await eventually { setup.store.state == .link(.connected(.away)) }
        #expect(setup.mac.streams.last?.address == StandInMac.away)
        #expect(setup.mac.streams.last?.headers["Last-Event-ID"] == "stand-in-1")

        // Home again, where the router gave the Mac another address.
        let new = URL(string: "https://192.168.1.77:8443")!
        setup.mac.set { $0.answersAt = [StandInMac.away, new] }
        setup.around.show(.found(new), of: setup.mac.id)
        try await eventually { setup.store.state == .link(.connected(.bonjour)) }
        #expect(setup.mac.streams.last?.address == new)
        #expect(setup.mac.streams.last?.headers["Last-Event-ID"] == "stand-in-1")
        // From here on it goes by what the Mac says of itself, which in the fixtures is the old address.
        #expect(try await setup.store.read(.me).phone.id == StandInMac.phone)
        #expect(setup.mac.asked.last?.address == new)
    }

    @Test func worksWithoutTailscale() async throws {
        let setup = try Setup(StandInMac(answersAt: [StandInMac.local]), addresses: .init(local: StandInMac.local))
        try await setup.connect()
        #expect(setup.store.state == .link(.connected(.saved)))
    }

    @Test func findsTheMacAtANewAddress() async throws {
        let new = URL(string: "https://192.168.1.77:8443")!, mac = StandInMac(answersAt: [new])
        let setup = try Setup(mac, around: StandInSurroundings(look: [mac.id: .found(new)]), addresses: .init(local: StandInMac.local))
        try await setup.connect()
        #expect(setup.store.state == .link(.connected(.bonjour)))
    }

    @Test func saysWhyItCantReachTheMac() async throws {
        let mac = StandInMac(answersAt: [])
        let setup = try Setup(mac, around: StandInSurroundings(onLocalNetwork: false), addresses: .init(local: StandInMac.local))
        setup.macs.foreground()
        try await eventually { setup.store.state == .link(.unreachable(.away)) }
        setup.around.move(onLocalNetwork: true)
        try await eventually { setup.store.state == .link(.unreachable(.notFound)) }
        setup.around.show(.denied, of: mac.id)
        try await eventually { setup.store.state == .link(.unreachable(.noPermission)) }
        // Allowed again, and the Mac is awake.
        setup.around.show(nil, of: mac.id)
        mac.set { $0.answersAt = [StandInMac.local] }
        try await eventually { setup.store.isConnected }
    }

    @Test func backgroundClosesEverything() async throws {
        let setup = try Setup()
        try await setup.connect()
        setup.macs.background()
        #expect(setup.store.state == .link(.off))
        let asked = setup.mac.asked.count
        setup.mac.drop()
        setup.around.move(onLocalNetwork: false)
        try await Task.sleep(for: .milliseconds(200))
        #expect(setup.mac.asked.count == asked)
        setup.macs.foreground()
        try await eventually { setup.store.isConnected }
    }
}
