import SwiftUI

/// One answer to choose from. Disabled while its Mac can't be reached.
struct AnswerRow: View {
    let title: String
    var about: String?
    let isChosen: Bool
    /// One of several that can be chosen together.
    var isOneOfMany = false
    let choose: () -> Void

    var body: some View {
        Button {
            Haptic.choose.play()
            choose()
        } label: {
            HStack(alignment: about == nil ? .center : .top, spacing: Space.item) {
                let mark = RoundedRectangle(cornerRadius: isOneOfMany ? Radius.tag : Size.icon / 2)
                ZStack {
                    if isChosen {
                        mark.fill(Palette.primary)
                        Glyph(.tick, 16).foregroundStyle(Palette.onPrimary)
                    } else {
                        mark.strokeBorder(Palette.outline, lineWidth: 2)
                    }
                }
                .frame(width: Size.icon, height: Size.icon)
                VStack(alignment: .leading, spacing: 0) {
                    Text(title).type(.strong).foregroundStyle(Palette.text)
                    if let about { Text(about).type(.meta).foregroundStyle(Palette.faint) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .buttonStyle(Box(isChosen: isChosen))
        .animation(.fade, value: isChosen)
        .accessibilityAddTraits(isChosen ? .isSelected : [])
    }

    private struct Box: ButtonStyle {
        let isChosen: Bool
        @Environment(\.isEnabled) private var isEnabled

        func makeBody(configuration: Configuration) -> some View {
            let shape = RoundedRectangle(cornerRadius: Radius.control)
            configuration.label
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.item)
                .frame(minHeight: Size.button)
                .background(isEnabled ? Palette.raised : .clear, in: shape)
                .overlay { shape.strokeBorder(isChosen ? Palette.primary : Palette.divider, lineWidth: isChosen ? 2 : 1) }
                .contentShape(shape)
                .modifier(Pressed(configuration.isPressed, scale: 0.985))
        }
    }
}
