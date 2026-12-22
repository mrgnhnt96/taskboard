import Foundation
import Testing
@testable import Taskboard

/// What the app asks for and can read, against every fixture of docs/PHONE-API.md.
struct ContractTests {
    // MARK: - Reads

    /// Decodes an answer, and checks nothing in it is dropped where the type can write itself again. Of the routes the
    /// Mac's own window reads too, the app takes only what it shows.
    private static func check<Value>(_ read: Read<Value>, _ all: inout [String: Fixtures.Exchange], whole: Bool = true) throws {
        let found = all.removeValue(forKey: read.target), fixture = try #require(found, "\(read.target)")
        let value = try JSONDecoder.phone.decode(Value.self, from: fixture.answer)
        guard let value = value as? any Encodable else { return }
        let kept = try plain(JSONEncoder.phone.encode(value)), sent = try plain(fixture.answer)
        #expect(whole ? kept == sent : Self.isPart(kept, of: sent), "\(read.target)")
    }

    private static func isPart(_ part: NSObject, of whole: NSObject) -> Bool {
        if let part = part as? [String: NSObject], let whole = whole as? [String: NSObject] {
            return part.allSatisfy { name, value in whole[name].map { isPart(value, of: $0) } ?? false }
        }
        if let part = part as? [NSObject], let whole = whole as? [NSObject] {
            return part.count == whole.count && zip(part, whole).allSatisfy(isPart)
        }
        return part == whole
    }

    @Test func reads() throws {
        var all = Dictionary(uniqueKeysWithValues: Fixtures.reads.map { ($0.target, $0) })
        try Self.check(.mac, &all)
        try Self.check(.me, &all)
        try Self.check(ListRead.projects.page(), &all)
        try Self.check(ListRead.needs().page(), &all)
        try Self.check(ListRead.needs(later: true, project: "webapp").page(), &all)
        try Self.check(ListRead.held.page(), &all)
        try Self.check(ListRead.closed.page(), &all)
        try Self.check(ListRead.goals(.running).page(limit: 1), &all)
        try Self.check(ListRead.goals(.running).page("c_MTc5MDAwMDAwMA", limit: 1), &all)
        try Self.check(.goal("G3"), &all)
        try Self.check(ListRead.goalPlans.page(), &all)
        try Self.check(.goalPlan(6), &all)
        try Self.check(ListRead.tasks(goal: "G3").page(), &all)
        try Self.check(ListRead.tasks(goal: "none", state: .queued, project: "webapp").page(), &all)
        try Self.check(.task("T11"), &all)
        try Self.check(ListRead.history(of: "T11").page(), &all)
        try Self.check(ListRead.attachments(of: "G3").page(), &all)
        try Self.check(.text(of: "T11", field: "detail", from: 4000), &all)
        try Self.check(.text(of: "plan:7", field: "words", from: 4000), &all)
        try Self.check(.text(of: "k_Vb81nXw2RkCq", field: "text", from: 4000), &all)
        try Self.check(ListRead.ideas(project: "webapp").page(), &all)
        try Self.check(.idea("I4"), &all)
        try Self.check(ListRead.backlog(project: "webapp", kind: .bug).page(), &all)
        try Self.check(.issue("B7"), &all)
        try Self.check(.release("R9"), &all)
        try Self.check(.release("unreleased", project: "webapp"), &all)
        try Self.check(ListRead.work(in: "unreleased", project: "webapp").page(), &all)
        try Self.check(.handled(), &all)
        try Self.check(.releases(project: "webapp"), &all, whole: false)
        try Self.check(.search("gift card", kind: "goal"), &all)
        try Self.check(.search("gift card", kind: "task"), &all, whole: false)
        try Self.check(.search("gift card", kind: "issue"), &all)
        // The stream's answer isn't JSON to read, and StreamTests has it.
        #expect(all.keys.filter { $0 != "/tasks/api/phone/events" }.isEmpty)
    }

    // MARK: - Actions

    private static func check<Value>(_ action: Action<Value>, _ all: inout ArraySlice<Fixtures.Exchange>) throws {
        let next = all.popFirst(), fixture = try #require(next), body = try #require(action.call.body)
        let fields = try #require(try JSONSerialization.jsonObject(with: body) as? [String: Any])
        #expect(fields["request_id"] as? String == action.id.uuidString.lowercased())
        #expect(action.call.method == "POST" && action.call.target == fixture.target)
        #expect(action.call.face == fixture.face, "\(fixture.target)")
        #expect(try plain(Fixtures.withoutId(body)) == plain(fixture.body!), "\(fixture.target)")
        if fixture.status == 200 {
            _ = try action.value(fixture.answer)
        } else {
            #expect(Refusal(Answer(status: fixture.status, headers: [:], body: fixture.answer)).code != .unknown)
        }
    }

    @Test func actions() throws {
        var all = Fixtures.actions[...]
        let question = "k_Vb81nXw2RkCq", stage = "k_h9UkMe1WsY7o", human = "k_Zx3Qd6BvT2fg", design = "k_Lw0eRr5Jm8Na"
        try Self.check(.answer("T12", for: question, "Cart"), &all)
        try Self.check(.answer("T12", for: question, "The cart, under the total.", when: .morning), &all)
        try Self.check(.answer("T22", for: "k_mB6rEq0Kz5Dy", "Carry on"), &all)
        try Self.check(.pick("T13", for: "k_c4TzY7uPq1Hs", [[1]]), &all)
        try Self.check(.pick("T13", for: "k_c4TzY7uPq1Hs", [[]], other: ["Dollars now, euros by spring."], when: .morning), &all)
        try Self.check(.takeBack("T15", for: "k_Nf6hWq9Ez2Tb"), &all)
        try Self.check(.approveDesign("T14", for: design), &all)
        try Self.check(.changeDesign("T14", for: design, note: "Make the balance bigger."), &all)
        try Self.check(.did("H4", for: human, note: "Test mode is on."), &all)
        try Self.check(.stillWaiting("H4", for: human, note: "The bank", until: "2026-09-24"), &all)
        try Self.check(.notNeeded("H4", for: human), &all)
        try Self.check(.cantDo("H4", for: human), &all)
        try Self.check(.reopen("H9"), &all)
        try Self.check(.continueWave("G5", 1, for: stage, face: false), &all)
        try Self.check(.continueWave("G5", 1, for: stage, face: true), &all)
        try Self.check(.continueWave("G5", 1, for: stage, face: true), &all)
        try Self.check(.continueWave("G6", 2, for: "k_Hd4Ws8Nq2MzL", face: true), &all)
        try Self.check(.putOff("task:T12", .minutes(60)), &all)
        try Self.check(.putOff("stage:G5:1", .tomorrow), &all)
        try Self.check(.putOff("task:H4", .after(goal: "G3")), &all)
        try Self.check(.putOff("task:H6", .back), &all)
        try Self.check(.bringBack("task:H6"), &all)
        try Self.check(.pullBack(40), &all)
        try Self.check(.run("G8"), &all)
        try Self.check(.run("G8", now: true, pastLimit: true), &all)
        try Self.check(.run("G8", at: .at("2026-09-21T17:00")), &all)
        try Self.check(.unscheduleGoal("G8"), &all)
        try Self.check(.pause("G3"), &all)
        try Self.check(.unpause("G3"), &all)
        try Self.check(.restart("G3"), &all)
        try Self.check(.stop(["T15"]), &all)
        try Self.check(.stop(["G3"]), &all)
        try Self.check(.newTask("Fix the footer links", detail: "Two go nowhere.", project: "webapp", start: false), &all)
        try Self.check(.newTask("Fix the footer links", project: "webapp", goal: "G3", start: true, notBacklog: true), &all)
        try Self.check(.start("T30"), &all)
        try Self.check(.start("T30", at: .at("2026-09-21T17:00")), &all)
        try Self.check(.unscheduleTask("T30"), &all)
        try Self.check(.resume("T22", .reopen), &all)
        try Self.check(.tryAgain("T21"), &all)
        let words = "Email people when their order ships, with a link to track it."
        try Self.check(.planGoal(words, project: "webapp", run: true), &all)
        try Self.check(.planGoal(words, project: "webapp", run: false), &all)
        try Self.check(.retryPlan(7, run: true), &all)
        try Self.check(.retryPlan(7, words: "Email people when an order ships.", run: false), &all)
        try Self.check(.dropPlan(7), &all)
        try Self.check(.dropGoal("G9"), &all)
        try Self.check(.restoreGoal("G9"), &all)
        try Self.check(
            .newIdea("Let people split a card between friends", detail: "Two people should be able to spend one card.", project: "webapp"), &all
        )
        try Self.check(.answerIdea("I4", round: 9, question: "who-pays", "The buyer"), &all)
        try Self.check(.digIdea("I4", focus: "How refunds would work", web: false), &all)
        try Self.check(.planIdea("I4"), &all)
        try Self.check(.shelveIdea("I4"), &all)
        try Self.check(.dropIdea("I4"), &all)
        try Self.check(
            .newIssue("The cart forgets a discount code", kind: .bug, project: "webapp", detail: "Go back from checkout and the code is gone."), &all
        )
        try Self.check(.promote("B7"), &all)
        try Self.check(.dropIssue("B7", reason: "The cart is being replaced."), &all)
        try Self.check(.reopenIssue("B7"), &all)
        try Self.check(.cutRelease("v2.4.1", project: "webapp", notes: "Fixes the upload.", .now), &all)
        try Self.check(.cutRelease("v2.5.0", project: "webapp", .after(["G3"])), &all)
        try Self.check(.cancelRelease(project: "webapp"), &all)
        try Self.check(.workToday(until: "20:00"), &all)
        try Self.check(.push(token: String(repeating: "0", count: 64), .sandbox), &all)
        try Self.check(.alerts([.finished: false]), &all)
        try Self.check(.leave, &all)
        #expect(all.isEmpty)
    }

    // MARK: - Refusals

    @Test func errors() throws {
        for one in Fixtures.objects("errors") {
            let answer = one["answer"] as! [String: Any]
            let refusal = Refusal(Answer(
                status: one["status"] as! Int, headers: one["headers"] as? [String: String] ?? [:], body: Fixtures.json(answer)
            ))
            #expect(refusal.code.rawValue == Fixtures.text(answer, "code"))
            #expect(refusal.text == Fixtures.text(answer, "error"))
            #expect(refusal.status == one["status"] as! Int)
            #expect(refusal.now == answer["now"] as? Int64)
            #expect(refusal.matches.map(\.ref) == (answer["matches"] as? [[String: String]] ?? []).map { $0["ref"]! })
            #expect((refusal.wait == .seconds(60)) == (refusal.code == .slowDown))
        }
    }

    @Test func aRefusalFromALaterMac() {
        let refusal = Refusal(Answer(status: 418, headers: [:], body: Data(#"{"error":"Short and stout.","code":"teapot"}"#.utf8)))
        #expect(refusal.code == .unknown && refusal.text == "Short and stout." && refusal.status == 418)
        #expect(Refusal(Answer(status: 502, headers: [:], body: Data("<html>".utf8))).code == .unknown)
    }
}
