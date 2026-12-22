import SwiftUI

@main
struct TaskboardApp: App {
    @UIApplicationDelegateAdaptor private var app: AppDelegate
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup { FrameView(frame: app.frame).environment(app.notifications) }
            .onChange(of: phase, initial: true) { _, phase in
                switch phase {
                case .active:
                    app.frame.unlock()
                    app.frame.macs.foreground()
                    Task { await app.notifications.check() }
                case .background: app.frame.macs.background()
                // The Face ID prompt and the app switcher: too short to let the streams go.
                default: break
                }
            }
    }
}

#if DEBUG && targetEnvironment(simulator)
#Preview { FrameView(frame: Frame(.standIn())) }
#endif
