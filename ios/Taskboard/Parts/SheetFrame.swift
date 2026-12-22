import SwiftUI

/// What rises from the bottom: a title, a way out, and as much room as it needs.
struct SheetFrame<Content: View>: View {
    let title: String
    /// Where Back goes. Without it the button closes the sheet.
    var back: (() -> Void)?
    @ViewBuilder let content: Content
    @Environment(\.dismiss) private var dismiss
    @State private var headerHeight: CGFloat = 68
    @State private var contentHeight: CGFloat = 252
    @AccessibilityFocusState private var isOnTitle: Bool

    init(_ title: String, back: (() -> Void)? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.back = back
        self.content = content()
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) { content }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.bottom, Space.item)
                .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { contentHeight = $0 }
        }
        .scrollBounceBehavior(.basedOnSize)
        .safeAreaInset(edge: .top, spacing: 0) {
            HStack(spacing: Space.item) {
                Text(title).type(.title).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityFocused($isOnTitle)
                Button(back == nil ? "Close" : "Back") { if let back { back() } else { dismiss() } }.buttonStyle(.small)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.top, Space.gutter)
            .padding(.bottom, Space.related)
            .background(Palette.raised)
            .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { headerHeight = $0 }
        }
        .presentationDetents([.height(headerHeight + contentHeight)])
        .presentationBackground(Palette.raised)
        .presentationCornerRadius(Radius.sheet)
        .onAppear { isOnTitle = true }
    }
}

/// A line in a sheet to choose or do.
struct Choice: View {
    let icon: Icon
    let title: String
    var about: String?
    /// Nil when it does something instead of being one of a set.
    var isChosen: Bool?
    /// It opens a page.
    var leads = false
    /// It loses something for good.
    var isGrave = false
    let choose: () -> Void

    var body: some View {
        Button(action: choose) {
            HStack(spacing: Space.item) {
                Glyph(icon).foregroundStyle(isGrave ? Tone.failed.colour : Palette.faint)
                VStack(alignment: .leading, spacing: 0) {
                    Text(title).type(isChosen == nil ? .body : .strong).foregroundStyle(isGrave ? Tone.failed.colour : Palette.text)
                    if let about { Text(about).type(.meta).foregroundStyle(Palette.faint) }
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                if isChosen == true { Glyph(.tick).foregroundStyle(Palette.link) }
                if leads { Glyph(.go, 16).foregroundStyle(Palette.faint) }
            }
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.related)
            .frame(minHeight: Size.button)
        }
        .buttonStyle(.wholeRow)
        .accessibilityAddTraits(isChosen == true ? .isSelected : [])
    }
}

/// Something needed for what a screen is about, with how to have it.
struct NeededRow: View {
    let icon: Icon
    let title: String
    let how: String

    var body: some View {
        HStack(alignment: .top, spacing: Space.item) {
            LineGlyph(icon, .strong).foregroundStyle(Palette.faint)
            VStack(alignment: .leading, spacing: 0) {
                Text(title).type(.strong).foregroundStyle(Palette.text)
                Text(how).type(.meta).foregroundStyle(Palette.faint)
            }
        }
        .padding(.vertical, Space.related)
        .accessibilityElement(children: .combine)
    }
}
