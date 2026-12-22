import SwiftUI

/// Something the owner should know about this screen, and what they can do about it.
struct Notice<Actions: View>: View {
    let words: String
    let tone: Tone
    var icon: Icon
    /// The actions go under the words even when there's room beside them.
    var isStacked: Bool
    @ViewBuilder let actions: Actions
    @Environment(\.isLargest) private var isLargest

    init(_ words: String, tone: Tone, icon: Icon = .off, isStacked: Bool = false, @ViewBuilder actions: () -> Actions = { EmptyView() }) {
        self.words = words
        self.tone = tone
        self.icon = icon
        self.isStacked = isStacked
        self.actions = actions()
    }

    var body: some View {
        let isStacked = isStacked || isLargest
        HStack(alignment: isStacked ? .top : .center, spacing: Space.item) {
            LineGlyph(icon, .meta).foregroundStyle(tone.colour)
            if isStacked {
                VStack(alignment: .leading, spacing: 0) {
                    text
                    // The links' own padding lines them up with the words.
                    ButtonStack { actions }.padding(.leading, -Space.related)
                }
            } else {
                text
                actions.fixedSize()
            }
        }
    }

    private var text: some View {
        Text(words).type(.meta).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct ButtonStack<Buttons: View>: View {
    @ViewBuilder let buttons: Buttons

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.related) { buttons }
            VStack(alignment: .leading, spacing: 0) { buttons }
        }
    }
}

extension View {
    /// A notice's box, in a header of this tone.
    func banner(on tone: Tone) -> some View {
        padding(.horizontal, Space.item)
            .padding(.vertical, Space.related)
            .background(tone == .plain ? Palette.sunken : Palette.raised.opacity(0.72), in: .rect(cornerRadius: Radius.control))
    }
}
