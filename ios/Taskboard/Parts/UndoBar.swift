import SwiftUI

/// Something the owner just did, and the one thing to do about it: take it back, or open it. It stays until it's used or dismissed: there's no time to
/// race.
struct Undo: Identifiable {
    let id = UUID()
    let text: String
    var verb = "Undo"
    /// Nil: it's only said.
    var undo: (@MainActor () -> Void)?
}

struct UndoBar: View {
    let undo: Undo
    let close: () -> Void

    var body: some View {
        HStack(spacing: Space.item) {
            Text(undo.text).type(.meta).frame(maxWidth: .infinity, alignment: .leading).padding(.vertical, Space.related)
            HStack(spacing: 0) {
                if let act = undo.undo {
                    Button {
                        act()
                        close()
                    } label: {
                        Text(undo.verb).underline().type(.metaStrong).bold().padding(.horizontal, Space.item).frame(minHeight: Size.hit).contentShape(.rect)
                    }
                }
                Button(action: close) { Glyph(.no, 20).frame(width: Size.hit, height: Size.hit).contentShape(.rect) }
                    .accessibilityLabel("Dismiss")
            }
        }
        .buttonStyle(.plain)
        .foregroundStyle(Palette.surface)
        .padding(.leading, Space.gutter)
        .padding(.trailing, Space.inside)
        .frame(maxWidth: Size.bar, minHeight: Size.button)
        .background(Palette.text, in: .rect(cornerRadius: Radius.control))
    }
}
