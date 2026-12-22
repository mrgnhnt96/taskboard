#if DEBUG && targetEnvironment(simulator)
import UIKit

/// Opens the app on stand-in Macs, to look at a screen without a real one: `--stand-in`, then any of `one` (a single
/// Mac), `new` (the first one is being connected), `work` (more plans and ideas than the fixtures have), `down` (the last Mac
/// doesn't answer), `offline` (none do), `away` (another network), `denied` (no local network permission), `lost` (they stop
/// answering after 8 seconds), `page` or `big` (the attached file is a saved page, or too big to send),
/// `sideways` (the phone is turned), `waiting`, `building` or `out` (a release), `closed` (the first Mac's work hours are over).
enum StandInLaunch {
    @MainActor static func frame() -> Frame? {
        let words = ProcessInfo.processInfo.arguments
        guard let place = words.firstIndex(of: "--stand-in") else { return nil }
        let asked = Set(words[(place + 1)...])
        if asked.contains("new") { return new() }
        var all = [StandInMac(), StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")]
        if asked.contains("one") { all.removeLast() }
        if asked.contains("work") { all[0].fill() }
        let attached = asked.contains("page") ? page : picture
        for mac in all {
            mac.set {
                $0.answers[Target.base + "/phone/needs/closed"] = closedToday
                $0.answers[Target.base + "/phone/needs/held"] = heldNow
                $0.heldUntil = String(Date.now.addingTimeInterval(86400).ISO8601Format().prefix(11)) + "08:00"
                $0.files["/tasks/files/12"] = attached
                $0.fileTakes = .seconds(1)
                if asked.contains("big") { $0.refuses["/tasks/files/12"] = "too_big" }
            }
        }
        let isCut = !asked.isDisjoint(with: ["offline", "away", "denied"])
        for mac in all where isCut || (asked.contains("down") && mac === all.last) { mac.set { $0.answersAt = [] } }
        if asked.contains("waiting") { all[0].say(at: "/releases") { $0["pending"] = waiting } }
        if asked.contains("building") { all[0].say(at: "/releases") { $0["pending"] = building } }
        if asked.contains("out") {
            all[0].say(at: "/releases") { fields in
                fields["releases"] = (fields["releases"] as! [[String: Any]]).map { $0.merging(["failed_at": NSNull(), "shipped": true]) { $1 } }
            }
        }
        if asked.contains("closed") {
            all[0].say(at: "/phone/mac") { $0["hours"] = ["on": true, "open": false, "span": "8:00 AM to 8:00 PM, every day", "next_open": String(Date.now.addingTimeInterval(86400).ISO8601Format().prefix(11)) + "08:00"] }
        }
        let around = StandInSurroundings(
            onLocalNetwork: !asked.contains("away"), look: asked.contains("denied") ? Dictionary(uniqueKeysWithValues: all.map { ($0.id, .denied) }) : [:]
        )
        let macs = Macs(world: .standIn(all, surroundings: around))
        for mac in all {
            var record = mac.record
            if isCut || asked.contains("down") { record.heard = .now.addingTimeInterval(-29 * 60) }
            if asked.contains("away") { record.addresses.away = nil }
            _ = try? macs.add(record, keys: StandInKeys.pair)
        }
        if asked.contains("sideways") {
            Task {
                try? await Task.sleep(for: .seconds(1))
                let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
                scenes.first?.requestGeometryUpdate(.iOS(interfaceOrientations: .landscapeRight))
            }
        }
        if asked.contains("lost") {
            Task {
                try? await Task.sleep(for: .seconds(8))
                for mac in all {
                    mac.set { $0.answersAt = [] }
                    mac.drop()
                }
            }
        }
        let frame = Frame(macs, settings: settings, drafts: .temporary)
        frame.makeListener = { StandInListener() }
        return frame
    }

    @MainActor private static var picture: Answer {
        let size = CGSize(width: 600, height: 900)
        let png = UIGraphicsImageRenderer(size: size).pngData { drawing in
            UIColor.systemTeal.setFill()
            drawing.fill(CGRect(origin: .zero, size: size))
            ("Checkout" as NSString).draw(at: CGPoint(x: 40, y: 60), withAttributes: [.font: UIFont.boldSystemFont(ofSize: 64), .foregroundColor: UIColor.white])
        }
        return Answer(status: 200, headers: ["Content-Type": "image/png"], body: png)
    }

    private static var page: Answer {
        let html = "<!DOCTYPE html><html><head><meta name=viewport content='width=device-width'></head><body><h1>Checkout</h1><p>Paid with a gift card.</p></body></html>"
        return Answer(status: 200, headers: ["Content-Type": "text/plain; charset=utf-8"], body: Data(html.utf8))
    }

    private static var waiting: [String: Any] {
        ["project": "webapp", "name": "v2.4.1", "notes": "Gift cards and faster search.", "after": [["ref": "G3", "state": "open", "title": "Gift cards", "done": 4, "total": 6]]]
    }

    private static var building: [String: Any] {
        [
            "project": "webapp", "name": "v2.4.1", "after": [], "running": true, "running_at": Date.now.addingTimeInterval(-4 * 60).ISO8601Format(),
            "log": (1...12).map { "[\($0)/12] Compiling the web app’s pages" }, "log_lines": 12,
        ]
    }

    /// The fixtures' were closed on a day long gone.
    private static var closedToday: Data? {
        guard let old = Fixtures.reads.first(where: { $0.route == "/phone/needs/closed" }),
              var page = try? JSONDecoder.phone.decode(Paged<ClosedTodo>.self, from: old.answer)
        else { return nil }
        for place in page.items.indices { page.items[place].at = .now.addingTimeInterval(-60 * Double(place + 1)) }
        return try? JSONEncoder.phone.encode(page)
    }

    /// The fixtures' went out long ago.
    private static var heldNow: Data? {
        guard let old = Fixtures.reads.first(where: { $0.route == "/phone/needs/held" }),
              var page = try? JSONDecoder.phone.decode(Paged<NeedsItem>.self, from: old.answer)
        else { return nil }
        for place in page.items.indices { page.items[place].held?.until = String(Date.now.addingTimeInterval(86400).ISO8601Format().prefix(11)) + "08:00" }
        return try? JSONEncoder.phone.encode(page)
    }

    private static var settings: UserDefaults { UserDefaults(suiteName: "stand-in-\(UUID().uuidString)")! }

    @MainActor private static func new() -> Frame {
        let mac = StandInMac(), code = "tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE", frame = Frame(Macs(world: .standIn([mac])), settings: settings, drafts: .temporary)
        mac.set {
            $0.code = code
            $0.saysYes = true
        }
        frame.connecting?.found(
            "taskboard-pair://v1?mac=\(mac.id)&name=Studio&url=https%3A%2F%2F192.168.1.20%3A8443&cert=\(mac.cert)&code=\(code)"
        )
        return frame
    }
}

/// Hears the same words each time, a few at once.
@MainActor final class StandInListener: Listener {
    private static let words = "Show how much of the gift card is left at checkout".split(separator: " ").map(String.init)
    private var speaking: Task<Void, Never>?
    private var tell: (@MainActor (Heard) -> Void)?

    func start(_ tell: @escaping @MainActor (Heard) -> Void) async throws(ListenError) {
        self.tell = tell
        again()
    }

    func again() {
        speaking?.cancel()
        speaking = Task { [tell] in
            for count in 1...Self.words.count {
                try? await Task.sleep(for: .milliseconds(250))
                if Task.isCancelled { return }
                tell?(.words(Self.words.prefix(count).joined(separator: " ")))
                tell?(.level(.random(in: 0.2...0.9)))
            }
        }
    }

    func stop() { speaking?.cancel() }
}
#endif
