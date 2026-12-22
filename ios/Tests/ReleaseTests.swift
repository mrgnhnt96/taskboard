import Foundation
import Testing
@testable import Taskboard

/// Releases: what's said of one, and cutting, following and cancelling it.
@MainActor
struct ReleaseTests {
    private let now = try! Date("2026-12-21T21:30:00Z", strategy: .iso8601)
    private var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: "America/Denver")!
        return calendar
    }

    /// The fixture's releases, changed.
    private func releases(_ change: (inout [String: Any]) -> Void = { _ in }) throws -> Releases {
        let answer = try #require(Fixtures.reads.first { $0.route == "/releases" }?.answer)
        var fields = try #require(try JSONSerialization.jsonObject(with: answer) as? [String: Any])
        change(&fields)
        return try JSONDecoder.phone.decode(Releases.self, from: Fixtures.json(fields))
    }

    /// The newest one, changed.
    private func newest(_ changes: [String: Any]) throws -> Releases {
        try releases { all in
            let one = (all["releases"] as! [[String: Any]])[0].merging(changes) { $1 }
            all["releases"] = [one]
        }
    }

    private static let waiting: [String: Any] = [
        "project": "webapp", "name": "v2.4.1", "after": [["ref": "G3", "state": "open", "title": "Gift cards", "done": 4, "total": 6]],
    ]

    private func word(_ releases: Releases) -> String? { (releases.current ?? releases.last)?.word(now: now, calendar: calendar) }

    // MARK: - What's said of one

    @Test func aFailedOneIsTheCurrentOne() throws {
        let all = try newest(["failed_at": "2026-12-21T19:14:00Z"])
        #expect(all.current?.state == .failed(try Date("2026-12-21T19:14:00Z", strategy: .iso8601), why: "The upload step timed out."))
        #expect(word(all)?.hasPrefix("Failed") == true)
        #expect(word(all)?.contains("12:14 PM") == true)
        #expect(all.earlier.isEmpty, "It isn't listed twice")
        #expect(all.last == nil)
    }

    @Test func aBuildThatIsWatchedIsBuildingUntilItsOut() throws {
        let cut = ["failed_at": NSNull(), "cut_at": "2026-12-21T21:26:00Z"] as [String: Any]
        #expect(try word(newest(cut.merging(["shipped": false]) { $1 })) == "Building, 4 min")
        #expect(try word(newest(cut.merging(["run_looking": true]) { $1 })) == "Building, 4 min")
        let out = try newest(cut.merging(["shipped": true]) { $1 })
        #expect(out.current == nil)
        #expect(word(out)?.hasPrefix("Out") == true)
        // The Mac can't see a build, so it isn't said to be out.
        #expect(try word(newest(cut))?.hasPrefix("Cut") == true)
    }

    @Test func aPendingOneComesFirst() throws {
        let waits = try releases { $0["pending"] = Self.waiting }
        #expect(waits.current?.name == "v2.4.1")
        #expect(word(waits)?.hasPrefix("Waiting for ") == true)
        #expect(waits.earlier.map(\.name) == ["v2.4.0"])
        let builds = try releases { $0["pending"] = Self.waiting.merging(["running": true, "running_at": "2026-12-21T21:26:00Z", "log": ["a", "b"]]) { $1 } }
        #expect(word(builds) == "Building, 4 min")
        #expect(builds.current?.log == ["a", "b"])
    }

    @Test func oneThatWasDroppedSaysWhy() throws {
        let all = try releases { $0["dropped"] = ["name": "v2.4.1", "why": "Gift cards was cancelled."] }
        #expect(all.current?.state == .failed(nil, why: "Gift cards was cancelled."))
    }

    @Test(arguments: [
        ("v2.4.0", "v2.4.1"), ("v2.9", "v2.10"), ("Build 041", "Build 042"), ("2.0.0-beta.9", "2.0.0-beta.10"), ("v1.2 rc", "v1.3 rc"), ("Spring", nil),
    ])
    func theNextNameIsOneHigher(name: String, next: String?) { #expect(Releases.next(after: name) == next) }

    @Test func aFailedNameIsUsedAgain() throws {
        #expect(try releases().nextName == "v2.4.0")
        #expect(try newest(["failed_at": NSNull(), "shipped": true]).nextName == "v2.4.1")
    }

    // MARK: - Cutting

    private let route = CutRoute(mac: "mac", project: "webapp", again: nil)

    private func bodies(_ mac: StandInMac, _ path: String = "/releases") throws -> [NSObject] {
        try mac.asked("POST", path).map { try plain(#require($0.body)) }
    }

    @Test func nothingIsSentUntilTheFormIsRight() async throws {
        let setup = try Setup(), out = try newest(["failed_at": NSNull(), "shipped": true])
        try await setup.connect()
        let form = CutForms().form(route, out)
        for (name, trouble) in [("  ", CutForm.Trouble.noName), ("v2.4.0", .taken("v2.4.0"))] {
            form.name = name
            #expect(await form.cut(on: setup.store, out) == nil)
            #expect(form.trouble == trouble)
        }
        form.name = "v2.4.1"
        #expect(form.trouble == nil, "It goes away as it's put right")
        form.waits = true
        #expect(await form.cut(on: setup.store, out) == nil)
        #expect(form.trouble == .noGoal, "Waiting for nothing would cut it at once")
        #expect(setup.mac.asked("POST", "/releases").isEmpty)
    }

    @Test func aGoalThatFinishedIsLetGo() async throws {
        let setup = try Setup()
        try await setup.connect()
        let form = CutForms().form(route, try releases())
        form.waits = true
        form.choose("G3")
        form.keep([])
        #expect(await form.cut(on: setup.store, nil) == nil)
        #expect(form.trouble == .noGoal)
        #expect(setup.mac.asked("POST", "/releases").isEmpty)
    }

    @Test func itsCutNowOrAfterGoals() async throws {
        let setup = try Setup(), all = try releases()
        try await setup.connect()
        let form = CutForms().form(route, all)
        form.notes = " Gift cards. "
        #expect(form.verb == "Cut v2.4.0")
        #expect(await form.cut(on: setup.store, all) == "v2.4.0")
        form.waits = true
        form.choose("G3")
        #expect(form.verb == "Cut it when it finishes")
        #expect(await form.cut(on: setup.store, all) == "v2.4.0")
        let sent = try bodies(setup.mac)
        #expect(sent.count == 2)
        #expect(sent[0].value(forKey: "notes") as? String == "Gift cards.")
        #expect(sent[0].value(forKey: "after") == nil)
        #expect(sent[1].value(forKey: "after") as? [String] == ["G3"])
        #expect(setup.mac.asked("POST", "/releases").allSatisfy { $0.face })
    }

    @Test func oneWithoutAnAnswerIsSentAgainAsItWas() async throws {
        let setup = try Setup(), all = try releases()
        try await setup.connect()
        let form = CutForms().form(route, all)
        setup.mac.set { $0.losesAnswers = true }
        #expect(await form.cut(on: setup.store, all) == nil)
        #expect(form.failure == "Not cut. Studio didn’t answer in time.")
        setup.mac.set { $0.losesAnswers = false }
        try await eventually { setup.store.isConnected }
        #expect(await form.cut(on: setup.store, all) == "v2.4.0")
        let ids = try bodies(setup.mac).map { $0.value(forKey: "request_id") as? String }
        #expect(ids.count >= 2)
        #expect(Set(ids).count == 1, "The Mac would cut it twice")
        form.name = "v2.5.0"
        _ = await form.cut(on: setup.store, all)
        #expect(try bodies(setup.mac).last?.value(forKey: "request_id") as? String != ids[0])
    }

    @Test func whatWasTypedStaysUntilItsSent() throws {
        let forms = CutForms(), all = try releases(), form = forms.form(route, all)
        form.name = "v3.0.0"
        #expect(forms.form(route, all) === form)
        forms.drop(route)
        #expect(forms.form(route, all).name == "v2.4.0")
    }

    // MARK: - Following and taking back

    @Test func itsFollowedByNameUntilItHasARef() async throws {
        let setup = try Setup()
        setup.mac.say(at: "/releases") { $0["pending"] = Self.waiting }
        try await setup.connect()
        let pages = Pages(ReleaseRoute(mac: setup.mac.id, project: "webapp", name: "v2.4.1"), on: setup.store)
        await pages.settle()
        #expect(pages.cut?.ref == nil)
        guard case .waiting = pages.cut?.state else { throw Failed("It waits") }
        setup.mac.say(at: "/releases") { all in
            all["pending"] = NSNull()
            let made = (all["releases"] as! [[String: Any]])[0]
            all["releases"] = [made.merging(["id": 10, "ref": "R10", "name": "v2.4.1", "failed_at": NSNull(), "shipped": false]) { $1 }, made]
        }
        await pages.refresh()
        #expect(pages.cut?.ref == "R10")
        guard case .building = pages.cut?.state else { throw Failed("It builds") }
    }

    @Test func oneThatWentAwaySaysSo() async throws {
        let setup = try Setup()
        try await setup.connect()
        let pages = Pages(ReleaseRoute(mac: setup.mac.id, project: "webapp", name: "v9"), on: setup.store)
        #expect(!pages.isGone, "Not before it was asked")
        await pages.settle()
        #expect(pages.isGone)
    }

    @Test func anUndoTheMacRefusesCanBeTriedAgain() async throws {
        let setup = try Setup()
        try await setup.connect()
        let frame = Frame(setup.macs, settings: UserDefaults(suiteName: "test-\(UUID().uuidString)")!)
        setup.mac.set { $0.losesAnswers = true }
        frame.cutAgain("v2.4.1", .cutRelease("v2.4.1", project: "webapp", .after(["G3"])), on: setup.store)
        try await eventually { frame.undos.last?.verb == "Try again" }
        setup.mac.set { $0.losesAnswers = false }
        try await eventually { setup.store.isConnected }
        let before = setup.mac.asked("POST", "/releases").count
        frame.undos.last?.undo?()
        try await eventually { setup.mac.asked("POST", "/releases").count > before }
        let sent = try bodies(setup.mac)
        #expect(Set(sent.map { $0.value(forKey: "request_id") as? String }).count == 1)
        #expect(sent.allSatisfy { $0.value(forKey: "after") as? [String] == ["G3"] })
    }

    private struct Failed: Error {
        init(_ what: String) { Issue.record(Comment(rawValue: what)) }
    }
}
