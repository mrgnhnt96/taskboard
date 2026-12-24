import UIKit
import UserNotifications

enum AlertPermission: Equatable, Sendable { case unasked, allowed, refused }

/// iOS's notifications. Tests have a centre of their own.
@MainActor
protocol AlertCentre: AnyObject {
    func permission() async -> AlertPermission
    /// iOS asks the owner once. After that it answers for them.
    func ask() async
    /// Asks Apple for this phone's token, which comes to the app delegate.
    func register()
    func delivered() async -> [Alert]
    func remove(_ ids: [String])
    func post(_ alert: Alert) async
    func badge(_ count: Int)
    /// Keeps the app running in the background until what this gives is called, or until iOS says the time is up.
    func hold(_ expired: @escaping @MainActor () -> Void) -> @MainActor () -> Void
}

final class PhoneAlerts: AlertCentre {
    private var centre: UNUserNotificationCenter { .current() }

    func permission() async -> AlertPermission {
        switch await centre.notificationSettings().authorizationStatus {
        case .notDetermined: .unasked
        case .denied: .refused
        default: .allowed
        }
    }

    func ask() async { _ = try? await centre.requestAuthorization(options: [.alert, .sound, .badge]) }
    func register() { UIApplication.shared.registerForRemoteNotifications() }
    func delivered() async -> [Alert] { await Self.read() }
    func remove(_ ids: [String]) { centre.removeDeliveredNotifications(withIdentifiers: ids) }
    func badge(_ count: Int) { centre.setBadgeCount(count) }

    func post(_ alert: Alert) async {
        let content = UNMutableNotificationContent()
        (content.title, content.subtitle, content.body) = (alert.title, alert.subtitle, alert.body)
        (content.categoryIdentifier, content.threadIdentifier) = (alert.category, alert.thread)
        content.sound = .default
        content.userInfo = alert.pushed.userInfo
        if let picture = MacFace.of(alert.pushed.mac)?.attachment() { content.attachments = [picture] }
        try? await centre.add(UNNotificationRequest(identifier: alert.id, content: content, trigger: nil))
    }

    func hold(_ expired: @escaping @MainActor () -> Void) -> @MainActor () -> Void {
        var held = UIBackgroundTaskIdentifier.invalid
        let end: @MainActor () -> Void = {
            guard held != .invalid else { return }
            UIApplication.shared.endBackgroundTask(held)
            held = .invalid
        }
        held = UIApplication.shared.beginBackgroundTask(withName: "answer") {
            MainActor.assumeIsolated {
                expired()
                // Long enough to say the answer didn't get there. iOS kills an app that holds on much longer.
                Task {
                    try? await Task.sleep(for: .seconds(1))
                    end()
                }
            }
        }
        return end
    }

    private nonisolated static func read() async -> [Alert] {
        await UNUserNotificationCenter.current().deliveredNotifications().compactMap { Alert($0.request) }
    }
}

extension Alert {
    /// Nil for one this app doesn't know.
    init?(_ request: UNNotificationRequest) {
        let content = request.content
        guard let pushed = Pushed(content.userInfo) else { return nil }
        self.init(
            id: request.identifier, title: content.title, subtitle: content.subtitle, body: content.body,
            category: content.categoryIdentifier, thread: content.threadIdentifier, pushed: pushed
        )
    }
}
