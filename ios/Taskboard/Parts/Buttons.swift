import SwiftUI

/// A button. One `main` in each section of a screen; the rest are `quiet`.
struct Pill: ButtonStyle {
    enum Look { case main, quiet, small, raised, danger, bar }

    let look: Look
    /// It sits on a tinted field, where the usual grey wouldn't show.
    var isOnTint = false
    @Environment(\.isEnabled) private var isEnabled

    private var isPrimary: Bool { look == .main || look == .bar }

    func makeBody(configuration: Configuration) -> some View {
        let isSmall = look == .small || look == .bar, isPressed = configuration.isPressed
        configuration.label
            .type(isSmall ? .metaStrong : .strong)
            .multilineTextAlignment(.center)
            .foregroundStyle(!isEnabled ? Palette.faint : isPrimary ? Palette.onPrimary : look == .danger ? Tone.failed.colour : Palette.text)
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.related)
            .frame(maxWidth: isSmall ? nil : .infinity, minHeight: isSmall ? Size.hit : Size.button)
            .background { shape(isPressed) }
            .contentShape(.rect(cornerRadius: Size.button / 2))
            .modifier(Pressed(isPressed, scale: 0.97))
    }

    @ViewBuilder private func shape(_ isPressed: Bool) -> some View {
        // A pill until the text takes a second line.
        let shape = RoundedRectangle(cornerRadius: Size.button / 2)
        if !isEnabled {
            shape.strokeBorder(Palette.outline)
        } else {
            shape.fill(look == .raised || isOnTint && !isPrimary ? Palette.raised : !isPrimary ? Palette.sunken : isPressed ? Palette.primaryPressed : Palette.primary)
        }
    }
}

/// Picks what a page is about, on the page's own colour.
struct BarPill: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .type(.metaStrong)
            .foregroundStyle(Palette.text)
            .padding(.horizontal, Space.item)
            .frame(minWidth: Size.hit, minHeight: Size.hit)
            .background(Palette.raised.opacity(0.72), in: .capsule)
            .contentShape(.capsule)
            .modifier(Pressed(configuration.isPressed, scale: 0.97))
    }
}

/// Words that do something, in a notice or under a text.
struct LinkWords: ButtonStyle {
    var colour = Palette.link

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .type(.metaStrong)
            .foregroundStyle(colour)
            .padding(.horizontal, Space.related)
            .frame(minHeight: Size.hit)
            .contentShape(.rect)
            .opacity(configuration.isPressed ? 0.6 : 1)
    }
}

/// A line across the screen that does something.
struct WholeRow: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .contentShape(.rect)
            .background(configuration.isPressed ? Palette.sunken : .clear)
    }
}

/// Gives way under a finger.
struct Pressed: ViewModifier {
    let isPressed: Bool
    let scale: CGFloat
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    init(_ isPressed: Bool, scale: CGFloat) {
        self.isPressed = isPressed
        self.scale = scale
    }

    func body(content: Content) -> some View {
        content
            .scaleEffect(isPressed && !reduceMotion ? scale : 1)
            .opacity(isPressed && reduceMotion ? 0.7 : 1)
            .animation(.press, value: isPressed)
    }
}

/// Buttons side by side, or under each other when they don't fit.
struct ButtonRow<Buttons: View>: View {
    @ViewBuilder let buttons: Buttons

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.related) { buttons }
            VStack(spacing: Space.related) { buttons }
        }
    }
}

extension ButtonStyle where Self == Pill {
    static var main: Pill { Pill(look: .main) }
    static var quiet: Pill { Pill(look: .quiet) }
    static var small: Pill { Pill(look: .small) }
    /// On a header's or a page's own colour.
    static var raised: Pill { Pill(look: .raised) }
    /// What can't be taken back.
    static var danger: Pill { Pill(look: .danger) }
}

extension ButtonStyle where Self == BarPill { static var onBar: BarPill { BarPill() } }
extension ButtonStyle where Self == LinkWords { static var words: LinkWords { LinkWords() } }
extension ButtonStyle where Self == WholeRow { static var wholeRow: WholeRow { WholeRow() } }
