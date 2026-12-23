import Flutter
import UIKit

@main
@objc class AppDelegate: FlutterAppDelegate, @preconcurrency FlutterImplicitEngineDelegate {
    private var channels: [AnyObject] = []

    override func application(
        _ application: UIApplication, didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]?
    ) -> Bool {
        super.application(application, didFinishLaunchingWithOptions: options)
    }

    func didInitializeImplicitFlutterEngine(_ engineBridge: FlutterImplicitEngineBridge) {
        GeneratedPluginRegistrant.register(with: engineBridge.pluginRegistry)
        guard let registrar = engineBridge.pluginRegistry.registrar(forPlugin: "Taskboard") else { return }
        let messenger = registrar.messenger(), camera = CameraChannel(messenger)
        registrar.register(camera, withId: CameraChannel.name)
        channels = [KeysChannel(messenger), NetworkChannel(messenger), PhoneChannel(messenger), ListenChannel(messenger), camera]
    }
}
