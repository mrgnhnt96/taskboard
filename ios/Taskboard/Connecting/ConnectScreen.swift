import SwiftUI

/// Connects a Mac: what's needed, its code, its yes, and that it's there.
struct ConnectScreen: View {
    let flow: ConnectFlow
    let edges: EdgeInsets
    let end: () -> Void
    @Environment(\.isLargest) private var isLargest
    @Environment(\.isLow) private var isLow
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(Notifications.self) private var notifications: Notifications?
    @State private var isAsking = false
    @AccessibilityFocusState private var isOnTitle: Bool

    /// The first Mac is when alerts start to mean something.
    private var offersAlerts: Bool { !flow.isAnother && (isAsking || notifications?.permission == .unasked) }

    var body: some View {
        let step = flow.step, says = Says(step, isAnother: flow.isAnother, again: flow.lapsed)
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    cancel(step)
                    // On its side, the iPhone has no room for both this and the camera.
                    if !isLow || step != .scan {
                        HStack(spacing: Space.item) {
                            Glyph(.phone, 40)
                            GoalThread(segments: says.segments, tone: says.tone)
                            Glyph(.mac, 56)
                        }
                        .foregroundStyle(says.tone.onTint)
                        .padding(.vertical, isLow ? Space.related : Space.section)
                        .accessibilityHidden(true)
                    }
                    Text(says.title).type(.headline).foregroundStyle(Palette.text)
                        .accessibilityAddTraits(.isHeader)
                        .accessibilityFocused($isOnTitle)
                    Text(says.text).type(.body).foregroundStyle(Palette.prose).padding(.top, Space.related)
                }
                .padding(.horizontal, Space.gutter)
                .padding(.bottom, Space.group)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background { says.tone.tint.padding(.top, -1000).padding(.horizontal, -200) }
                stepBody(step).padding(.horizontal, Space.gutter).padding(.vertical, Space.group)
                if isLargest { dock(step) }
            }
        }
        .scrollBounceBehavior(.basedOnSize)
        .safeAreaInset(edge: .bottom, spacing: 0) { if !isLargest { dock(step) } }
        .background(Palette.surface.ignoresSafeArea())
        .animation(.recolour.still(reduceMotion), value: says)
        .onChange(of: step) { _, step in
            switch step {
            case .finding: Haptic.press.play()
            case .done: Haptic.sent.play()
            case .failed: Haptic.refused.play()
            default: break
            }
            isOnTitle = true
        }
        .onAppear { isOnTitle = true }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape) { if canCancel(step) { leave() } }
    }

    // MARK: - Leaving

    private func canCancel(_ step: ConnectFlow.Step) -> Bool {
        if case .done = step { false } else { flow.isAnother || step != .start }
    }

    private func leave() { flow.isAnother ? end() : flow.cancel() }

    private func cancel(_ step: ConnectFlow.Step) -> some View {
        Button("Cancel", action: leave)
            .buttonStyle(.words)
            .padding(.leading, -Space.related)
            .frame(minHeight: Size.button)
            .opacity(canCancel(step) ? 1 : 0)
            .disabled(!canCancel(step))
            .accessibilityHidden(!canCancel(step))
    }

    // MARK: - Each step

    @ViewBuilder private func stepBody(_ step: ConnectFlow.Step) -> some View {
        switch step {
        case .start:
            VStack(alignment: .leading, spacing: 0) {
                NeededRow(icon: .wifi, title: "Same network as the Mac", how: "Usually your home or office Wi-Fi.")
                NeededRow(icon: .mac, title: "Taskboard open on the Mac", how: "Settings, then Phones, shows the code.")
            }
        case .scan: ScanBox(flow: flow)
        case let .confirm(_, check):
            VStack(alignment: .leading, spacing: 0) {
                Text("Both screens show").type(.meta).foregroundStyle(Palette.faint)
                Text(check.prefix(3) + " " + check.dropFirst(3)).type(.headline).monospacedDigit().foregroundStyle(Palette.text)
            }
            .accessibilityElement()
            .accessibilityLabel("Both screens show \(check.map(String.init).joined(separator: " "))")
        case .done:
            if offersAlerts {
                VStack(alignment: .leading, spacing: Space.related) {
                    Text("Hear when an agent is stuck").type(.title).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                    Text("An alert comes when a question, a failure or a finished goal needs you. On the Mac’s network, short questions can be answered from the lock screen.")
                        .type(.body).foregroundStyle(Palette.prose)
                }
            }
        case .finding, .failed: EmptyView()
        }
    }

    private func dock(_ step: ConnectFlow.Step) -> some View {
        ButtonRow {
            switch step {
            case .start: Button("Scan the code") { flow.scan() }.buttonStyle(.main)
            case .scan:
                #if DEBUG
                PasteLink(flow: flow)
                #endif
            case .finding, .confirm: Button("Scan again") { flow.scan() }.buttonStyle(.quiet)
            case .done:
                if offersAlerts {
                    Button("Not now", action: end).buttonStyle(.quiet).disabled(isAsking)
                    Button("Turn on alerts", action: turnOnAlerts).buttonStyle(.main).disabled(isAsking)
                } else {
                    Button("Done", action: end).buttonStyle(.main)
                }
            case let .failed(failure):
                ForEach(failure.ways.reversed(), id: \.self) { way in
                    Button(way.title) { go(way) }.buttonStyle(way == failure.ways.first ? .main : .quiet)
                }
            }
        }
        .frame(maxWidth: Size.bar)
        .frame(maxWidth: .infinity, alignment: isLow ? .trailing : .center)
        .padding(.horizontal, Space.gutter)
        .padding(.vertical, Space.item)
        .background { Palette.surface.ignoresSafeArea() }
        .overlay(alignment: .top) { if !isLargest { Palette.divider.frame(height: 1).ignoresSafeArea(edges: .horizontal) } }
        .opacity(Self.hasButtons(step) ? 1 : 0)
    }

    /// A released app has nothing to press while the camera looks.
    private static func hasButtons(_ step: ConnectFlow.Step) -> Bool { step != .scan || Address.debugBuild }

    private func turnOnAlerts() {
        isAsking = true
        Task {
            await notifications?.turnOn()
            end()
        }
    }

    private func go(_ way: ConnectFlow.Failure.Way) {
        switch way {
        case .scan: flow.scan()
        case .again: flow.again()
        case .settings: openURL(URL(string: UIApplication.openSettingsURLString)!)
        }
    }
}

private extension ConnectFlow.Failure.Way {
    var title: String {
        switch self {
        case .scan: "Scan again"
        case .again: "Try again"
        case .settings: "Open Settings"
        }
    }
}

/// How a step looks and what it says.
@MainActor
struct Says: Equatable {
    var tone: Tone
    var segments: [GoalThread.Segment]
    var title: String
    var text: String

    init(_ step: ConnectFlow.Step, isAnother: Bool, again name: String? = nil) {
        switch step {
        case .start:
            (tone, segments) = (.working, [.waiting, .waiting, .waiting, .waiting])
            if let name {
                (title, text) = ("Connect \(name) again", "It no longer knows this iPhone. Scanning its code connects the two again.")
                return
            }
            title = isAnother ? "Connect another Mac" : "Connect your Mac"
            text = isAnother ? "Its goals and questions join the ones already here."
                : "Your agents keep working there. This iPhone shows what they need and sends your answers."
        case .scan:
            (tone, segments) = (.working, [.running, .waiting, .waiting, .waiting])
            (title, text) = ("Point at the code", "On the Mac, open Taskboard, then Settings, then Phones.")
        case let .finding(mac):
            (tone, segments) = (.working, [.done, .running, .waiting, .waiting])
            (title, text) = ("Finding \(mac)", "If iOS asks, allow Taskboard to use your local network.")
        case let .confirm(mac, _):
            (tone, segments) = (.needs, [.done, .done, .current, .waiting])
            (title, text) = ("Confirm on \(mac)", "It is asking whether to let “\(UIDevice.current.name)” in.")
        case let .done(mac, needs):
            (tone, segments) = (.done, [.done, .done, .done, .done])
            title = "\(mac) is connected"
            text = needs == 0 ? "Nothing there needs you." : needs == 1 ? "1 thing there needs you." : "\(needs) things there need you."
        case let .failed(failure):
            (tone, segments) = (.failed, [.done, .current, .waiting, .waiting])
            (title, text) = (failure.title, failure.text)
        }
    }
}

/// The camera, and why what it sees is no good.
private struct ScanBox: View {
    let flow: ConnectFlow
    @State private var access: CameraAccess?
    @Environment(\.isLow) private var isLow
    @Environment(\.openURL) private var openURL

    var body: some View {
        VStack(spacing: Space.gutter) {
            ZStack {
                Palette.media
                if access == .allowed { CodeCamera { flow.found($0) } }
                Corners().stroke(Palette.onMedia, style: StrokeStyle(lineWidth: 3, lineCap: .round))
            }
            .aspectRatio(1, contentMode: .fit)
            .frame(maxWidth: isLow ? 200 : 320)
            .clipShape(.rect(cornerRadius: Radius.sheet))
            .frame(maxWidth: .infinity)
            .accessibilityElement()
            .accessibilityLabel("Camera, looking for the code on the Mac")
            if access == .refused {
                Notice("The camera is off for Taskboard.", tone: .failed, icon: .no) {
                    Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }.buttonStyle(.words)
                }
            } else if let problem = flow.scanProblem {
                Notice(problem, tone: .failed, icon: .stop)
            }
        }
        .task { access = await CameraAccess.ask() }
        .onChange(of: flow.scanProblem) { _, problem in
            guard let problem else { return }
            Haptic.refused.play()
            AccessibilityNotification.Announcement(problem).post()
        }
    }
}

/// Where to hold the code.
private struct Corners: Shape {
    func path(in rect: CGRect) -> Path {
        let box = rect.insetBy(dx: rect.width * 0.18, dy: rect.height * 0.18), long = box.width * 0.25, bend = Radius.control
        var path = Path()
        for (x, y, right, down) in [(box.minX, box.minY, 1.0, 1.0), (box.maxX, box.minY, -1, 1), (box.maxX, box.maxY, -1, -1), (box.minX, box.maxY, 1, -1)] {
            path.move(to: CGPoint(x: x, y: y + long * down))
            path.addLine(to: CGPoint(x: x, y: y + bend * down))
            path.addQuadCurve(to: CGPoint(x: x + bend * right, y: y), control: CGPoint(x: x, y: y))
            path.addLine(to: CGPoint(x: x + long * right, y: y))
        }
        return path
    }
}

#if DEBUG
/// A simulator has no camera to point at the code.
private struct PasteLink: View {
    let flow: ConnectFlow

    var body: some View {
        Button("Paste a link instead") { flow.found(UIPasteboard.general.string ?? "") }.buttonStyle(.quiet)
    }
}
#endif
