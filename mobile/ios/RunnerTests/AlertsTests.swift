import Foundation
import Testing
import UserNotifications
@testable import Runner

/// Notifications while Flutter isn't running: answered on the lock screen, taken back, and counted on the badge.
@MainActor
struct AlertsTests {
    private static let options = "k_Vb81nXw2RkCq"
    private let desk = Desk()

    // MARK: - Answering

    @Test func anOptionIsSentAsItsLabel() async throws {
        desk.settings.set(["mac_1": 4, "mac_2": 3], forKey: "needs-counts")
        desk.wire.answers { request throws(WireError) in
            request.httpMethod == "GET" ? .json(#"{"id":"mac_1","needs":3}"#) : .fine
        }
        let alert = Alert.question()
        desk.centre.shown = [alert, .question(mac: "mac_2")]
        await desk.alerts.act(alert, action: "tb.option.1", words: nil)
        #expect(try desk.sent == Sent("/tasks/api/tasks/12/answer", ["for": Self.options, "text": "Account", "when": "now"]))
        #expect(desk.centre.posted.isEmpty && desk.centre.held == 1 && desk.centre.released == 1)
        #expect(desk.centre.shown.map(\.pushed.mac) == ["mac_2"])
        #expect(desk.centre.badges == [6], "Nothing else says how many wait now")
    }

    @Test func aTypedReply() async throws {
        await desk.alerts.act(.question(options: nil), action: "tb.reply", words: "Gift cards")
        #expect(try desk.sent?.body["text"] == "Gift cards" as NSString)
    }

    @Test func aPickerTakesTheChoice() async throws {
        await desk.alerts.act(.question(isPicker: true), action: "tb.option.1", words: nil)
        #expect(try desk.sent == Sent("/tasks/api/tasks/12/pick", ["for": Self.options, "answers": [[1]]]))
    }

    @Test func clearingOneSendsNothing() async {
        await desk.alerts.act(.question(), action: UNNotificationDismissActionIdentifier, words: nil)
        #expect(desk.wire.heard.isEmpty && desk.alerts.takeTapped() == nil)
    }

    @Test func oneThatCannotReachTheMacIsToldOfAndForgotten() async throws {
        desk.wire.answers { _ throws(WireError) in throw .notSent }
        let alert = Alert.question()
        await desk.alerts.act(alert, action: "tb.option.0", words: nil)
        let said = try #require(desk.centre.posted.first)
        #expect(said.title == "Answer not sent" && said.category == AlertButtons.unsent)
        #expect(said.body == "“Cart” didn’t reach Mac Studio. It didn’t answer.\nWhich page should it link from?")
        #expect(said.pushed.key == alert.pushed.key && desk.wire.posts.isEmpty && desk.centre.released == 1)

        // It keeps the answer through iOS, and sends it only when asked to.
        desk.wire.answers { _ throws(WireError) in .fine }
        var again = said
        again.pushed = try #require(Pushed(said.pushed.userInfo))
        await desk.alerts.act(again, action: AlertButtons.again, words: nil)
        #expect(try desk.sent?.body["text"] == "Cart" as NSString)
        await desk.alerts.act(again, action: AlertButtons.question, words: nil)
        #expect(desk.alerts.takeTapped() == again && desk.wire.posts.count == 1)
    }

    @Test func aLostConnection() async throws {
        desk.wire.answers { request throws(WireError) in
            if request.httpMethod == "POST" { throw .lost }
            return .fine
        }
        await desk.alerts.act(.question(), action: "tb.option.0", words: nil)
        #expect(desk.wire.posts.count == 2 && desk.wire.posts[0].httpBody == desk.wire.posts[1].httpBody)
        #expect(desk.centre.posted.first?.title == "Answer may not have arrived")
    }

    @Test(arguments: [
        ("already_handled", "You answered this on the Mac at 2:05 PM."),
        ("unpaired", "“Cart” didn’t reach Mac Studio. This iPhone isn’t connected to it any more."),
    ])
    func whatTryingAgainCannotHelp(code: String, says: String) async throws {
        desk.wire.answers { request throws(WireError) in
            guard request.httpMethod == "POST" else { return .fine }
            return .json(#"{"error":"You answered this on the Mac at 2:05 PM.","code":"\#(code)"}"#, status: 409)
        }
        await desk.alerts.act(.question(), action: "tb.option.0", words: nil)
        let said = try #require(desk.centre.posted.first)
        #expect(said.body == "\(says)\nWhich page should it link from?" && said.category.isEmpty)
    }

    @Test func iOSEndsTheTime() async throws {
        desk.wire.answers { request throws(WireError) in
            if request.httpMethod == "GET" { return .fine }
            do { try await Task.sleep(for: .seconds(60)) } catch { throw .cancelled }
            return .fine
        }
        let answering = Task { await desk.alerts.act(.question(), action: "tb.option.0", words: nil) }
        while desk.wire.posts.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        desk.centre.expire()
        await answering.value
        #expect(desk.centre.posted.map(\.title) == ["Answer may not have arrived"] && desk.centre.released == 1)
    }

    // MARK: - Opening

    @Test func aTappedOneWaitsForDart() async {
        var told = 0
        desk.alerts.onTap = { told += 1 }
        let alert = Alert.question()
        await desk.alerts.act(alert, action: UNNotificationDefaultActionIdentifier, words: nil)
        #expect(told == 1 && desk.alerts.takeTapped() == alert && desk.alerts.takeTapped() == nil)
        #expect(desk.wire.heard.isEmpty)
    }

    // MARK: - Taking back, and the badge

    @Test func handledSomewhereElse() async throws {
        desk.settings.set(["mac_1": 4], forKey: "needs-counts")
        desk.wire.answers { _ throws(WireError) in .json(#"{"needs":2}"#) }
        desk.centre.shown = [.question(), .question(key: "k_other"), .question(mac: "mac_2")]
        await desk.alerts.takeBack(try #require(TakenBack(["tb": ["v": 1, "mac": "mac_1", "withdraw": [Self.options]]])))
        #expect(desk.centre.shown.map(\.pushed.key) == ["k_other", Self.options] && desk.centre.badges == [2])
        #expect(desk.wire.posts.isEmpty)
    }

    /// Dart has the badge while the app is open, and nothing is known before it first said a count.
    @Test func theBadgeIsLeftAlone() async throws {
        let taken = try #require(TakenBack(["tb": ["v": 1, "mac": "mac_1", "withdraw": ["k"]]]))
        await desk.alerts.takeBack(taken)
        let open = Desk(isOpen: true)
        open.settings.set(["mac_1": 4], forKey: "needs-counts")
        await open.alerts.takeBack(taken)
        #expect(desk.centre.badges.isEmpty && open.centre.badges.isEmpty && open.wire.heard.isEmpty)
    }

    @Test func dartSaysTheCounts() {
        desk.alerts.count(["mac_1": 4, "mac_2": 3])
        #expect(desk.centre.badges == [7] && desk.settings.dictionary(forKey: "needs-counts") as? [String: Int] == ["mac_1": 4, "mac_2": 3])
    }

    // MARK: - What it works with

    private struct Sent: Equatable {
        var path: String
        var body: [String: NSObject]
        init(_ path: String, _ body: [String: Any]) {
            self.path = path
            self.body = body.compactMapValues { $0 as? NSObject }
        }
    }

    /// The app started by a notification: nothing is connected.
    @MainActor
    private struct Desk {
        let wire = StandInWire(), centre = StandInCentre()
        let settings = UserDefaults(suiteName: "test-\(UUID().uuidString)")!
        let alerts: Alerts

        init(isOpen: Bool = false) {
            alerts = Alerts(centre: centre, sender: MacSender(wire: wire, macs: [.sample()]), settings: settings, isOpen: { isOpen })
        }

        /// The last answer, without the id each one has.
        var sent: Sent? {
            get throws {
                guard let post = wire.posts.last, let path = post.url?.path(), let body = post.httpBody else { return nil }
                var fields = try #require(try JSONSerialization.jsonObject(with: body) as? [String: Any])
                #expect((fields.removeValue(forKey: "request_id") as? String)?.count == 36)
                return Sent(path, fields)
            }
        }
    }
}

private extension Alert {
    static func question(
        mac: String = "mac_1", key: String = "k_Vb81nXw2RkCq", options: [String]? = ["Cart", "Account"], isPicker: Bool = false
    ) -> Alert {
        var tb: [String: Any] = ["v": 1, "mac": mac, "kind": "question", "what": "question", "key": key, "ref": "T12"]
        if let options { tb["ask"] = ["picker": isPicker, "options": options] }
        return Alert(
            id: "\(mac).\(key)", title: "Question", subtitle: "T12", body: "Which page should it link from?\n1. Cart\n2. Account",
            category: "tb.question.2", thread: mac, pushed: Pushed(["tb": tb])!
        )
    }
}

@MainActor
private final class StandInCentre: AlertCentre {
    var shown: [Alert] = []
    private(set) var posted: [Alert] = []
    private(set) var badges: [Int] = []
    private(set) var held = 0, released = 0
    private var expired: (@MainActor () -> Void)?

    func permission() async -> AlertPermission { .allowed }
    func ask() async {}
    func register() {}
    func delivered() async -> [Alert] { shown }
    func remove(_ ids: [String]) { shown.removeAll { ids.contains($0.id) } }
    func post(_ alert: Alert) async { posted.append(alert) }
    func badge(_ count: Int) { badges.append(count) }
    func hold(_ expired: @escaping @MainActor () -> Void) -> @MainActor () -> Void {
        held += 1
        self.expired = expired
        return { [weak self] in self?.released += 1 }
    }
    func expire() { expired?() }
}
