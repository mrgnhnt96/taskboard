#if DEBUG && targetEnvironment(simulator)
import UIKit

/// Opens the app on stand-in Macs, to look at a screen without a real one: `--stand-in`, then any of `one` (a single
/// Mac), `new` (the first one is being connected), `down` (the last Mac doesn't answer), `offline` (none do), `away` (another
/// network), `denied` (no local network permission), `lost` (they stop answering after 8 seconds), `sideways` (the phone is
/// turned).
enum StandInLaunch {
    @MainActor static func frame() -> Frame? {
        let words = ProcessInfo.processInfo.arguments
        guard let place = words.firstIndex(of: "--stand-in") else { return nil }
        let asked = Set(words[(place + 1)...])
        if asked.contains("new") { return new() }
        var all = [StandInMac(), StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")]
        if asked.contains("one") { all.removeLast() }
        let isCut = !asked.isDisjoint(with: ["offline", "away", "denied"])
        for mac in all where isCut || (asked.contains("down") && mac === all.last) { mac.set { $0.answersAt = [] } }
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
        return Frame(macs, settings: settings)
    }

    private static var settings: UserDefaults { UserDefaults(suiteName: "stand-in-\(UUID().uuidString)")! }

    @MainActor private static func new() -> Frame {
        let mac = StandInMac(), code = "tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE", frame = Frame(Macs(world: .standIn([mac])), settings: settings)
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
#endif
