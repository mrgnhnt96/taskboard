import UIKit
import UserNotifications

/// What happens to notifications while Flutter may not be running: answering one from the lock screen, taking back what
/// was handled elsewhere, and the badge after either. A tapped one waits here until Dart asks what to open.
@MainActor
final class Alerts: NSObject {
    let centre: any AlertCentre
    private let sender: MacSender
    private let settings: UserDefaults
    /// Dart is connected and keeps the badge by itself.
    private let isOpen: @MainActor () -> Bool
    private var tapped: Alert?

    /// Tells Dart that one was tapped.
    var onTap: (@MainActor () -> Void)?

    init(
        centre: any AlertCentre = PhoneAlerts(), sender: MacSender = MacSender(), settings: UserDefaults = .standard,
        isOpen: @escaping @MainActor () -> Bool = { UIApplication.shared.applicationState == .active }
    ) {
        self.centre = centre
        self.sender = sender
        self.settings = settings
        self.isOpen = isOpen
    }

    // MARK: - What was done with one

    func act(_ alert: Alert, action: String, words: String?) async {
        if let reply = Reply(action: action, words: words) {
            await answer(alert, reply)
        } else if action == AlertButtons.again, let unsent = alert.pushed.unsent {
            await answer(alert, unsent)
        } else if action == UNNotificationDefaultActionIdentifier || action == AlertButtons.question {
            tapped = alert
            onTap?()
        }
    }

    /// The one that was tapped last, once.
    func takeTapped() -> Alert? {
        defer { tapped = nil }
        return tapped
    }

    /// Sends an answer. One that doesn't get there is told of and then forgotten.
    private func answer(_ alert: Alert, _ reply: Reply) async {
        let pushed = alert.pushed
        let (first, tell) = AsyncStream.makeStream(of: MacError?.self)
        let sending = Task { tell.yield(await send(reply, to: pushed)) }
        // The Mac may still have done it when the time is up.
        let done = centre.hold {
            sending.cancel()
            tell.yield(.cancelled)
        }
        defer { done() }
        for await trouble in first {
            if let trouble {
                await centre.post(Alert(alert, unsent: reply, to: try? sender.mac(pushed.mac).shown, trouble))
            } else {
                await takeBack([pushed.key], of: pushed.mac)
                await recount(pushed.mac)
            }
            return
        }
    }

    private func send(_ reply: Reply, to pushed: Pushed) async -> MacError? {
        guard let call = Call.answer(reply, to: pushed) else { return .unreadable }
        do throws(MacError) {
            _ = try await sender.send(call, to: sender.mac(pushed.mac))
            return nil
        } catch {
            return error
        }
    }

    // MARK: - Taking back

    /// A background push says these were handled somewhere else.
    func takeBack(_ taken: TakenBack) async {
        await takeBack(taken.withdraw, of: taken.mac)
        await recount(taken.mac)
    }

    private func takeBack(_ keys: [String], of mac: String) async {
        let gone = await centre.delivered().filter { $0.pushed.mac == mac && keys.contains($0.pushed.key) }
        if !gone.isEmpty { centre.remove(gone.map(\.id)) }
    }

    // MARK: - The badge

    private static let counts = "needs-counts"

    /// How much waits on the owner on each Mac, as Dart has it.
    func count(_ needs: [String: Int]) {
        settings.set(needs, forKey: Self.counts)
        centre.badge(needs.values.reduce(0, +))
    }

    /// Asks one Mac, since nothing says how it is while the app is in the background.
    private func recount(_ id: String) async {
        guard !isOpen(), var needs = settings.dictionary(forKey: Self.counts) as? [String: Int],
              let mac = try? sender.mac(id), let data = try? await sender.send(Call(target: Target.mac), to: mac),
              let about = try? JSONDecoder.phone.decode(About.self, from: data)
        else { return }
        needs[id] = about.needs
        // Dart may have opened meanwhile, and knows more.
        if !isOpen() { count(needs) }
    }

    private struct About: Decodable { var needs: Int }
}

extension Alerts: UNUserNotificationCenterDelegate {
    /// The app is open, and shows it by itself.
    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter, willPresent _: UNNotification, withCompletionHandler done: @escaping (UNNotificationPresentationOptions) -> Void
    ) { done([.banner, .list]) }

    nonisolated func userNotificationCenter(
        _: UNUserNotificationCenter, didReceive response: UNNotificationResponse, withCompletionHandler done: @escaping () -> Void
    ) {
        nonisolated(unsafe) let done = done
        guard let alert = Alert(response.notification.request) else { return done() }
        let action = response.actionIdentifier, words = (response as? UNTextInputNotificationResponse)?.userText
        Task { @MainActor in
            await act(alert, action: action, words: words)
            done()
        }
    }
}
