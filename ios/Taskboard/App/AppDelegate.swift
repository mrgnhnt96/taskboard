import UIKit
import UserNotifications

/// A notification can start the app without opening it, so what answers one is made here and not by a view.
final class AppDelegate: NSObject, UIApplicationDelegate {
    let frame: Frame
    let notifications: Notifications

    override init() {
        #if DEBUG && targetEnvironment(simulator)
        frame = StandInLaunch.frame() ?? Frame(Macs())
        #else
        frame = Frame(Macs())
        #endif
        notifications = Notifications(frame, centre: PhoneAlerts())
    }

    func application(_: UIApplication, didFinishLaunchingWithOptions _: [UIApplication.LaunchOptionsKey: Any]? = nil) -> Bool {
        let centre = UNUserNotificationCenter.current()
        Task { await AlertButtons.add(AlertButtons.fixed) }
        // By now, or iOS drops the answer that started the app.
        centre.delegate = self
        notifications.start()
        return true
    }

    func applicationProtectedDataDidBecomeAvailable(_: UIApplication) { frame.unlock() }

    func application(_: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) { notifications.took(token) }

    func application(
        _: UIApplication, didReceiveRemoteNotification userInfo: [AnyHashable: Any],
        fetchCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void
    ) {
        guard let taken = TakenBack(userInfo) else { return done(.noData) }
        Task {
            await notifications.pushed(taken)
            done(.newData)
        }
    }
}

extension AppDelegate: UNUserNotificationCenterDelegate {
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
            if let reply = Reply(action: action, words: words) {
                await notifications.answer(alert, reply)
            } else if action == AlertButtons.again, let unsent = alert.pushed.unsent {
                await notifications.answer(alert, unsent)
            } else if action == UNNotificationDefaultActionIdentifier || action == AlertButtons.question {
                notifications.open(alert)
            }
            done()
        }
    }
}
