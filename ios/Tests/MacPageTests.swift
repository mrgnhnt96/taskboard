import Foundation
import Testing
@testable import Taskboard

/// A Mac's page: what it says, its hours, its alerts, and leaving it.
@MainActor
struct MacPageTests {
    private let now = try! Date("2026-12-22T03:15:00Z", strategy: .iso8601)
    private var frame: UserDefaults { UserDefaults(suiteName: "test-\(UUID().uuidString)")! }

    /// The fixture's Mac, in Denver, where it's 8:15 PM.
    private func mac(_ change: (inout [String: Any]) -> Void = { _ in }) throws -> Mac {
        let answer = try #require(Fixtures.reads.first { $0.route == "/phone/mac" }?.answer)
        var fields = try #require(try JSONSerialization.jsonObject(with: answer) as? [String: Any])
        change(&fields)
        return try JSONDecoder.phone.decode(Mac.self, from: Fixtures.json(fields))
    }

    // MARK: - What it says

    @Test func whatItsDoing() throws {
        for (goals, tasks, words) in [(0, 0, "No agents working"), (1, 1, "1 agent working on 1 goal"), (3, 4, "4 agents working on 3 goals"), (0, 2, "2 agents working")] {
            #expect(try mac { $0["running"] = ["goals": goals, "tasks": tasks] }.work == words)
        }
    }

    @Test func usageIsSaidOnceLittleIsLeft() throws {
        #expect(try mac().hotUsage == nil)
        #expect(try mac { $0["usage"] = [["key": "five_hour", "label": "5h", "pct": 92.4]] }.hotUsage == "92% of Claude’s 5-hour limit used")
        #expect(try mac { $0["usage"] = [["key": "seven_day", "label": "7d", "pct": 92]] }.hotUsage == nil)
    }

    @Test func whenUsageStartsOver() throws {
        let calendar = try mac().calendar
        func words(_ hours: Double) -> String? {
            Mac.Usage(key: "five_hour", label: "", pct: 1, resetsAt: now.addingTimeInterval(hours * 3600)).reset(now: now, calendar: calendar)
        }
        #expect(words(2) == "Resets at 10:15 PM")
        #expect(words(24) == "Resets Tuesday at 8:15 PM")
        #expect(words(-1) == nil)
    }

    @Test func howItsReached() async throws {
        let setup = try Setup()
        #expect(setup.store.how == "Looking for it")
        try await setup.connect()
        #expect(setup.store.how == "Connected on this network")
        let away = try Setup(StandInMac(answersAt: []), around: StandInSurroundings(onLocalNetwork: false), addresses: .init(local: StandInMac.local))
        away.macs.foreground()
        try await eventually { away.store.isGone }
        #expect(away.store.how == "You’re away from its network")
    }

    // MARK: - Hours

    private func hours(_ hours: [String: Any], goals: Int = 0) throws -> WorkHours {
        WorkHours(try mac {
            $0["hours"] = hours
            $0["running"] = ["goals": goals, "tasks": goals]
        }, now: now)
    }

    @Test func workHoursInWords() throws {
        let closed: [String: Any] = ["on": true, "open": false, "span": "8:00 AM to 8:00 PM, every day", "next_open": "2026-12-22T08:00"]
        #expect(try hours(closed, goals: 2) == WorkHours(title: "Closed until 8:00 AM", lines: ["2 goals are finishing", "8:00 AM to 8:00 PM, every day"], way: .extend))
        #expect(try hours(["on": true, "open": true, "span": "8:00 AM to 9:00 PM, every day"]) == WorkHours(title: "Open now", lines: ["8:00 AM to 9:00 PM, every day"], way: .extend))
        #expect(try hours(["on": true, "open": true, "today_until": "22:30"]) == WorkHours(title: "Working until 10:30 PM", lines: [], way: .stop))
        #expect(try hours(["on": false, "open": true]) == WorkHours(title: "Always open", lines: [], way: .none))
    }

    @Test(arguments: [("00:05", "12:05 AM"), ("08:00", "8:00 AM"), ("12:00", "12:00 PM"), ("22:30", "10:30 PM"), ("23:59", "midnight")])
    func clocks(text: String, words: String) { #expect(WorkHours.clock(text) == words) }

    @Test func aTimeThatPassedOnTheMacIsntOffered() throws {
        #expect(try WorkHours.choices(mac(), now: now) == ["22:30", "23:30", "23:59"])
        // 10:30 PM in Denver. Asking for it now would mean tomorrow.
        #expect(try WorkHours.choices(mac(), now: now.addingTimeInterval(135 * 60)) == ["23:30", "23:59"])
        #expect(try WorkHours.choices(mac { $0["tz"] = "America/New_York" }, now: now) == ["22:30", "23:30", "23:59"])
        #expect(try WorkHours.choices(mac { $0["tz"] = "Europe/London" }, now: now.addingTimeInterval(-4 * 3600)) == ["23:30", "23:59"])
    }

    // MARK: - Alerts

    @Test func anAlertIsSavedToItsMac() async throws {
        let setup = try Setup()
        try await setup.connect()
        let alerts = AlertsOf(setup.store)
        #expect(!alerts.isKnown, "It isn't said to be off before it's read")
        try await eventually { alerts[.finished] == true }
        setup.mac.say(at: "/phone/me") { me in
            var alerts = me["alerts"] as! [String: Any]
            alerts["finished"] = false
            me["alerts"] = alerts
        }
        await alerts.set(.finished, false)
        #expect(alerts[.finished] == false)
        #expect(alerts[.question] == true)
        #expect(alerts.failed == nil)
        let sent = try #require(setup.mac.asked("POST", "/phone/alerts").first?.body)
        #expect(String(decoding: sent, as: UTF8.self).contains(#""finished":false"#))
        #expect(!String(decoding: sent, as: UTF8.self).contains("question"), "Only what was switched")
    }

    @Test func aSwitchMovesBackWhenItsRefused() async throws {
        let setup = try Setup()
        try await setup.connect()
        let alerts = AlertsOf(setup.store)
        try await eventually { alerts[.idle] == true }
        setup.mac.set { $0.losesAnswers = true }
        await alerts.set(.idle, false)
        #expect(alerts[.idle] == true)
        #expect(alerts.failed?.kind == .idle)
        #expect(alerts.failed?.isOn == false)
        #expect(alerts.failed?.why == "“Nothing is running” is still on. Studio didn’t answer in time.")
    }

    // MARK: - Leaving

    @Test func disconnectingTellsTheMac() async throws {
        let setup = try Setup()
        try await setup.connect()
        let frame = Frame(setup.macs, settings: frame)
        frame.push(MacRoute.one(setup.mac.id))
        await frame.disconnect(setup.store)
        #expect(setup.macs.all.isEmpty)
        #expect(frame.isAtRoot)
        #expect(setup.mac.asked("POST", "/phone/leave").count == 1)
    }

    @Test func aMacThatCantBeReachedIsForgottenAllTheSame() async throws {
        let setup = try Setup(StandInMac(answersAt: []))
        setup.macs.foreground()
        try await eventually { setup.store.isGone }
        await Frame(setup.macs, settings: frame).disconnect(setup.store)
        #expect(setup.macs.all.isEmpty)
    }
}
