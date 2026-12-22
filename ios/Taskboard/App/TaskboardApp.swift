import SwiftUI

@main
struct TaskboardApp: App {
    @State private var macs = Macs()
    @Environment(\.scenePhase) private var phase

    var body: some Scene {
        WindowGroup {
            ContentView(macs: macs)
        }
        .onChange(of: phase, initial: true) { _, phase in
            switch phase {
            case .active: macs.foreground()
            case .background: macs.background()
            // The Face ID prompt and the app switcher: too short to let the streams go.
            default: break
            }
        }
    }
}

/// The screens go here once they're designed. Until then it lists the Macs and whether they're connected.
struct ContentView: View {
    let macs: Macs

    var body: some View {
        List(macs.all) { mac in
            LabeledContent(mac.name) {
                Image(systemName: mac.isConnected ? "checkmark.circle" : "circle.dotted")
                    .accessibilityLabel(mac.isConnected ? "Connected" : "Not connected")
            }
        }
    }
}

#if DEBUG && targetEnvironment(simulator)
#Preview { ContentView(macs: .standIn()) }
#endif
