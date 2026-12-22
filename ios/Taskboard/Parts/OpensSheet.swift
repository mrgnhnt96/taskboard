import SwiftUI

extension View {
    /// Opens a sheet over this. With Reduce Motion on it fades in and out where iOS would slide it.
    func opens<Item: Identifiable>(_ item: Binding<Item?>, @ViewBuilder _ sheet: @escaping (Item) -> some View) -> some View {
        self.sheet(item: item) { sheet($0).modifier(FadesAway()) }.modifier(FadesOver(isOpen: item.wrappedValue != nil))
    }

    func opens(_ isOpen: Binding<Bool>, @ViewBuilder _ sheet: @escaping () -> some View) -> some View {
        self.sheet(isPresented: isOpen) { sheet().modifier(FadesAway()) }.modifier(FadesOver(isOpen: isOpen.wrappedValue))
    }

    /// The same, over the whole screen.
    func covers<Item: Identifiable>(_ item: Binding<Item?>, @ViewBuilder _ cover: @escaping (Item) -> some View) -> some View {
        fullScreenCover(item: item) { cover($0).modifier(FadesAway()) }.modifier(FadesOver(isOpen: item.wrappedValue != nil))
    }
}

private struct FadesOver: ViewModifier {
    let isOpen: Bool
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content
            .transaction(value: isOpen) { if reduceMotion { $0.disablesAnimations = true } }
            .onChange(of: isOpen) { if reduceMotion { WindowFade.start() } }
    }
}

/// On the sheet itself: when it's closed, iOS clears the shade behind it at once and the sheet a moment later.
private struct FadesAway: ViewModifier {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func body(content: Content) -> some View {
        content.onDisappear { if reduceMotion { WindowFade.start() } }
    }
}

@MainActor private enum WindowFade {
    /// iOS changes what's up at once, and the window fades to how it is then.
    static func start() {
        let windows = UIApplication.shared.connectedScenes.compactMap { ($0 as? UIWindowScene)?.keyWindow }
        let fade = CATransition()
        fade.type = .fade
        fade.duration = 0.16
        fade.timingFunction = CAMediaTimingFunction(name: .linear)
        for window in windows { window.layer.add(fade, forKey: "sheet") }
    }
}
