import SwiftUI

@main
struct TaskboardApp: App {
    @State private var frame: Frame
    @Environment(\.scenePhase) private var phase

    init() {
        #if DEBUG && targetEnvironment(simulator)
        _frame = State(initialValue: StandInLaunch.frame() ?? Frame(Macs()))
        #else
        _frame = State(initialValue: Frame(Macs()))
        #endif
    }

    var body: some Scene {
        WindowGroup { FrameView(frame: frame) }
            .onChange(of: phase, initial: true) { _, phase in
                switch phase {
                case .active: frame.macs.foreground()
                case .background: frame.macs.background()
                // The Face ID prompt and the app switcher: too short to let the streams go.
                default: break
                }
            }
    }
}

#if DEBUG && targetEnvironment(simulator)
#Preview { FrameView(frame: Frame(.standIn())) }
#endif
