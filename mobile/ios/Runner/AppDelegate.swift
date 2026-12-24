import Flutter
import UIKit
import UserNotifications

@main
@objc class AppDelegate: FlutterAppDelegate, @preconcurrency FlutterImplicitEngineDelegate {
    /// A notification can start the app without opening it, so what answers one is made here and not with the engine.
    private let alerts = Alerts()
    private var channels: [AnyObject] = []
    private var alertsChannel: AlertsChannel?

    override func application(
        _ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        Task { await AlertButtons.add(AlertButtons.fixed) }
        let hasLaunched = super.application(application, didFinishLaunchingWithOptions: options)
        // By now, or iOS drops the answer that started the app. After Flutter, so that it stays this one.
        UNUserNotificationCenter.current().delegate = alerts
        return hasLaunched
    }

    override func application(_: UIApplication, didRegisterForRemoteNotificationsWithDeviceToken token: Data) {
        alertsChannel?.took(token)
    }

    override func application(
        _ application: UIApplication, didReceiveRemoteNotification userInfo: [AnyHashable: Any],
        fetchCompletionHandler done: @escaping (UIBackgroundFetchResult) -> Void
    ) {
        guard let taken = TakenBack(userInfo) else { return done(.noData) }
        Task {
            await alerts.takeBack(taken)
            done(.newData)
        }
    }

    func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
        GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
        guard let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "Taskboard") else { return }
        let messenger = registrar.messenger(), camera = CameraChannel(messenger)
        registrar.register(camera, withId: CameraChannel.name)
        alertsChannel = AlertsChannel(messenger, alerts)
        channels = [
            KeysChannel(messenger), NetworkChannel(messenger), PhoneChannel(messenger), ListenChannel(messenger),
            PickChannel(messenger), camera,
        ]
    }
}
