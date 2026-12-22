import Foundation
import Observation

/// Which alerts one Mac sends to this phone. A switch moves at once, and moves back when the Mac doesn't take it.
@MainActor @Observable
final class AlertsOf {
    private(set) var failed: (kind: AlertKind, isOn: Bool, why: String)?
    private let me: Page<Me>
    /// What was switched and isn't read back yet.
    private var asked: [AlertKind: Bool] = [:]
    @ObservationIgnored private var turns: [AlertKind: Int] = [:]
    @ObservationIgnored private let mac: MacStore

    init(_ mac: MacStore) {
        self.mac = mac
        me = mac.me()
    }

    /// Nil until the Mac was ever asked.
    subscript(_ kind: AlertKind) -> Bool? { asked[kind] ?? me.value?.alerts[kind] }

    var isKnown: Bool { me.value != nil }

    /// Why none arrive, whatever is chosen.
    var trouble: String? {
        switch me.value?.push.state {
        case .off, .refused: me.value?.push.why ?? "\(mac.name) can’t send alerts to this iPhone."
        default: nil
        }
    }

    func set(_ kind: AlertKind, _ isOn: Bool) async {
        let turn = turns[kind, default: 0] + 1
        turns[kind] = turn
        asked[kind] = isOn
        failed = nil
        do throws(MacError) {
            _ = try await mac.perform(.alerts([kind: isOn]))
            await me.refresh()
        } catch {
            guard turns[kind] == turn else { return }
            if let why = error.words(on: mac.name) {
                failed = (kind, isOn, "“\(kind.title)” is still \(isOn ? "off" : "on"). \(why)")
                Haptic.refused.play()
            }
        }
        // A later switch is still on its way.
        if turns[kind] == turn { asked[kind] = nil }
    }
}
