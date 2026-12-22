import SwiftUI

/// The board's switch. The system's is a paler grey while it's off.
struct BoardSwitch: ToggleStyle {
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    func makeBody(configuration: Configuration) -> some View {
        Button { configuration.isOn.toggle() } label: {
            HStack(spacing: Space.item) {
                configuration.label.frame(maxWidth: .infinity, alignment: .leading)
                Capsule().fill(configuration.isOn ? Palette.primary : Palette.outline)
                    .frame(width: 52, height: 32)
                    .overlay(alignment: configuration.isOn ? .trailing : .leading) {
                        Circle().fill(Palette.onPrimary).frame(width: 26, height: 26).padding(3)
                    }
                    .animation(.spring.still(reduceMotion), value: configuration.isOn)
                    .opacity(isEnabled ? 1 : 0.5)
            }
            .frame(minHeight: Size.hit)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityRepresentation { Toggle(isOn: configuration.$isOn) { configuration.label } }
    }
}

extension ToggleStyle where Self == BoardSwitch {
    static var board: BoardSwitch { BoardSwitch() }
}
