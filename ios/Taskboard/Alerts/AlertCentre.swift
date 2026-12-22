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

    /// What each category of the contract can be answered with.
    static let categories: Set<UNNotificationCategory> = {
        let options = Reply.options.enumerated().map {
            UNNotificationAction(identifier: $1, title: "\($0 + 1)", options: .authenticationRequired)
        }
        let reply = UNTextInputNotificationAction(
            identifier: Reply.action, title: "Reply", options: .authenticationRequired, textInputButtonTitle: "Send", textInputPlaceholder: ""
        )
        let actions: [String: [UNNotificationAction]] = [
            "tb.question": [reply], "tb.question.open": [], "tb.approve": [], "tb.broken": [], "tb.idle": [], "tb.finished": [],
        ].merging((1...3).flatMap { [("tb.question.\($0)", options.prefix($0) + [reply]), ("tb.pick.\($0)", Array(options.prefix($0)))] }) { $1 }
        return Set(actions.map { UNNotificationCategory(identifier: $0, actions: $1, intentIdentifiers: []) })
    }()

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
