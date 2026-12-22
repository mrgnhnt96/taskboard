import Foundation
import Testing
@testable import Taskboard

@MainActor
struct FrameTests {
    private let now = try! Date("2026-12-21T21:30:00Z", strategy: .iso8601)
    private var settings: UserDefaults { UserDefaults(suiteName: "test-\(UUID().uuidString)")! }

    private func mac(_ name: String, _ state: MacLink.State, after reason: Unreachable? = nil, heard minutes: Double? = nil) -> Lost.Reading {
        Lost.Reading(id: name, name: name, state: .link(state), reason: reason, heard: minutes.map { now.addingTimeInterval(-$0 * 60) })
    }

    private func lost(_ macs: Lost.Reading..., offers: Bool = false) -> [Lost] { Lost.about(macs, offersTailscale: offers, now: now) }

    // MARK: - What's said of a lost connection

    @Test func nothingIsWrong() {
        #expect(lost(mac("Studio", .connected(.saved)), mac("mini", .connected(.away))).isEmpty)
        // Just opened, and still looking.
        #expect(lost(mac("Studio", .looking)).isEmpty)
    }

    @Test func oneOfThem() {
        let some = lost(mac("Studio", .connected(.saved)), mac("mini", .unreachable(.noAnswer)))
        #expect(some == [Lost(words: "Can’t reach mini.", tone: .idle, way: .tryAgain(["mini"]))])
    }

    @Test func allOfThem() {
        #expect(lost(mac("Studio", .unreachable(.notFound))).first?.words == "Lost connection to Studio.")
        let both = lost(mac("Studio", .unreachable(.notFound)), mac("mini", .unreachable(.away)))
        #expect(both == [Lost(words: "Lost connection to both Macs.", tone: .failed, way: .tryAgain(["Studio", "mini"]))])
        #expect(
            lost(mac("a", .unreachable(.notFound)), mac("b", .unreachable(.notFound)), mac("c", .unreachable(.notFound))).first?.words
                == "Lost connection to all your Macs."
        )
    }

    @Test func away() {
        let macs = [mac("Studio", .unreachable(.away)), mac("mini", .unreachable(.away))]
        let first = Lost.about(macs, offersTailscale: true, now: now), later = Lost.about(macs, offersTailscale: false, now: now)
        #expect(first.map(\.way) == [.tailscale] && later.map(\.way) == [.tryAgain(["Studio", "mini"])])
        #expect(first.first?.words == "You’re away from your Macs’ network, so nothing can be sent.")
        #expect(lost(macs[0]).first?.words == "You’re away from Studio’s network, so nothing can be sent.")
    }

    @Test func noPermission() {
        let one = lost(mac("Studio", .unreachable(.noPermission)))
        #expect(one == [Lost(words: "Local Network is off for Taskboard, so it can’t find Studio.", tone: .failed, way: .settings)])
        #expect(lost(mac("a", .unreachable(.noPermission)), mac("b", .unreachable(.noPermission))).first?.words.contains("your Macs") == true)
    }

    /// The words stay while it's tried again.
    @Test func tryingAgain() {
        let one = lost(mac("Studio", .looking, after: .notFound))
        #expect(one.first?.words == "Lost connection to Studio." && one.first?.isTrying == true)
    }

    /// Of several, the one that was heard from longest ago.
    @Test func lastUpdated() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = .gmt
        #expect(Lost.time(now, now: now, calendar: calendar) == "9:30 PM")
        #expect(Lost.time(now, now: now.addingTimeInterval(86400), calendar: calendar) == "Dec 21, 9:30 PM")
        let words = lost(mac("a", .unreachable(.notFound), heard: 5), mac("b", .unreachable(.notFound), heard: 25)).first?.words
        #expect(words == "Lost connection to both Macs. Last updated \(Lost.time(now.addingTimeInterval(-25 * 60), now: now)).")
    }

    @Test func aMacThatForgotThisPhone() {
        let macs = lost(mac("Studio", .unpaired), mac("mini", .oldMac("Update Taskboard on mini.")), mac("Air", .oldApp("Update this app.")))
        #expect(macs.map(\.way) == [.connectAgain("Studio"), .tryAgain(["mini"]), .none])
        #expect(macs.map(\.words) == ["Studio no longer knows this iPhone.", "Update Taskboard on mini.", "Update this app."])
    }

    // MARK: - The frame

    private func two() async throws -> (Frame, [StandInMac], Macs) {
        let all = [StandInMac(), StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")]
        let macs = Macs(world: .standIn(all, pace: .quick))
        for mac in all { try macs.add(mac.record, keys: StandInKeys.pair) }
        macs.foreground()
        try await eventually { macs.all.allSatisfy { $0.isConnected && $0.mac != nil } }
        return (Frame(macs, settings: settings), all, macs)
    }

    @Test func oneMacOrAll() async throws {
        let (frame, _, macs) = try await two()
        #expect(frame.only == nil && frame.shown.count == 2 && frame.needs == 20)
        frame.show(only: macs.all[1])
        #expect(frame.shown.map(\.name) == ["Laptop"] && frame.needs == 10 && frame.name(of: macs.all[1]) == nil)
        // The chosen one is gone: back to all there are.
        macs.forget(macs.all[1].id)
        #expect(frame.only == nil && frame.shown.map(\.name) == ["Studio"])
    }

    @Test func rowsOfBothInTurn() async throws {
        let (frame, _, _) = try await two()
        let goals = Together<GoalRow>({ $0.goals(.running) }) { $0.updatedAt > $1.updatedAt }
        goals.follow(frame.shown)
        try await eventually { !goals.isUnknown }
        // The fixtures have one goal a page.
        #expect(goals.rows.count == 2 && goals.total == 4 && goals.hasMore)
        await goals.more()
        #expect(!goals.hasMore)
        let rows = goals.rows
        #expect(rows.count == goals.total && Set(rows.map(\.id)).count == rows.count)
        #expect(rows.map(\.item.updatedAt) == rows.map(\.item.updatedAt).sorted(by: >))
        goals.follow([frame.shown[0]])
        #expect(goals.rows.allSatisfy { $0.mac.name == "Studio" } && goals.rows.count == rows.count / 2)
    }

    @Test func whatWasDroppedTodayIsStillThereWhenTheAppOpensAgain() async throws {
        let (_, _, macs) = try await two()
        let settings = settings, frame = Frame(macs, settings: settings), list = macs.all[0].backlog(project: "webapp", kind: .bug)
        try await eventually { list.isLoaded }
        let issue = try #require(list.rows.first)
        frame.dropped = [
            DroppedIssue(mac: macs.all[0].id, issue: issue, at: .now), DroppedIssue(mac: macs.all[1].id, issue: issue, at: .now.addingTimeInterval(-172_800)),
        ]
        #expect(Frame(macs, settings: settings).dropped == [frame.dropped[0]], "For the rest of its day")
    }

    @Test func tabs() async throws {
        let (frame, _, _) = try await two()
        frame.offer(Undo(text: "Sent") {})
        frame.offer(Undo(text: "Held") {})
        frame.drop(frame.undos[1])
        #expect(frame.undos.map(\.text) == ["Sent"])
        frame.go(to: .goals)
        #expect(frame.tab == .goals && frame.undos.isEmpty && frame.tops[.goals] == nil)
        frame.paths[.goals, default: .init()].append("G3")
        #expect(!frame.isAtRoot)
        // Again: out of what's open, and to the top.
        frame.go(to: .goals)
        #expect(frame.isAtRoot && frame.tops[.goals] == 1)
    }

    @Test func tailscaleIsOfferedOnce() throws {
        let settings = settings, macs = Macs(world: .standIn([StandInMac()], pace: .quick))
        let frame = Frame(macs, settings: settings)
        #expect(frame.offersTailscale)
        frame.tailscaleWasOffered()
        #expect(!frame.offersTailscale && !Frame(macs, settings: settings).offersTailscale)
    }

    @Test func withoutAMac() throws {
        let macs = Macs(world: .standIn([StandInMac()], pace: .quick)), frame = Frame(macs, settings: settings)
        let first = try #require(frame.connecting)
        #expect(!first.isAnother)
        frame.endConnecting()
        #expect(frame.connecting != nil && frame.connecting !== first)
    }

    // MARK: - Where the phone is

    @Test func anotherNetwork() throws {
        let home = Subnet(address: 0xC0A8_0114, mask: 0xFFFF_FF00), mac = try #require(URL(string: "https://192.168.1.20:8443"))
        #expect(Subnet.areAnyNear(mac, [home]))
        #expect(!Subnet.areAnyNear(mac, [Subnet(address: 0x0A00_0005, mask: 0xFF00_0000)]))
        // Nothing can be told from a name or without a network.
        #expect(Subnet.areAnyNear(try #require(URL(string: "https://studio.local:8443")), [Subnet(address: 1, mask: .max)]) && Subnet.areAnyNear(mac, []))
    }

    @Test func awayOnAnotherWiFi() async throws {
        let setup = try Setup(StandInMac(answersAt: []), addresses: .init(local: StandInMac.local, away: nil))
        setup.around.move(onLocalNetwork: true, isNear: false)
        setup.macs.foreground()
        try await eventually { setup.store.state == .link(.unreachable(.away)) }
        setup.around.move(onLocalNetwork: true)
        try await eventually { setup.store.state == .link(.unreachable(.notFound)) }
    }

    /// It's said after opening the app again too.
    @Test func whenItWasLastHeard() async throws {
        let setup = try Setup()
        #expect(setup.store.record.heard == nil)
        try await setup.connect()
        let before = try #require(setup.store.record.heard)
        setup.macs.background()
        let after = try #require(setup.store.record.heard)
        #expect(after > before)
        let kept = try #require(Macs(world: setup.world).all.first?.record.heard)
        #expect(abs(kept.timeIntervalSince(after)) < 1)
    }

    @Test func theReasonStaysWhileItIsTriedAgain() async throws {
        let setup = try Setup(StandInMac(answersAt: []))
        setup.macs.foreground()
        try await eventually { setup.store.lastReason != nil }
        setup.store.tryNow()
        #expect(setup.store.state == .link(.looking) && setup.store.isGone)
        setup.mac.set { $0.answersAt = [StandInMac.local] }
        try await eventually { setup.store.isConnected }
        #expect(setup.store.lastReason == nil && !setup.store.isGone)
    }
}
