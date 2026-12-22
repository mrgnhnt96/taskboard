import SwiftUI

/// One thing's page: what it is in a header of its state's colour, what's known of it, and what can be done with it.
struct DetailPage<Head: View, Content: View, Foot: View>: View {
    let title: String
    let tone: Tone
    /// What's being set up here is left with a word instead of an arrow.
    let cancels: Bool
    let refresh: (() async -> Void)?
    @ViewBuilder let head: Head
    @ViewBuilder let content: Content
    @ViewBuilder let foot: Foot
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @State private var isScrolled = false

    init(
        _ title: String, tone: Tone = .plain, cancels: Bool = false, refresh: (() async -> Void)? = nil, @ViewBuilder head: () -> Head,
        @ViewBuilder content: () -> Content, @ViewBuilder foot: () -> Foot = { EmptyView() }
    ) {
        self.title = title
        self.tone = tone
        self.cancels = cancels
        self.refresh = refresh
        self.head = head()
        self.content = content()
        self.foot = foot()
    }

    var body: some View {
        // Where the screen is short of height, the bar scrolls away and the buttons come after the contents instead of over them.
        let isPinned = !isLow && !isLargest
        let page = ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    if !isPinned { bar }
                    head
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .background { tone.tint.padding(.top, -1000).padding(.horizontal, -200) }
                content
                if !isPinned { actions.padding(.top, Space.group) }
            }
            .padding(.bottom, Space.group)
        }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 40 } action: { isScrolled = $1 }
        .scrollDismissesKeyboard(.interactively)
        .safeAreaInset(edge: .top, spacing: 0) {
            if isPinned { bar.background { tone.tint.ignoresSafeArea() } } else { StatusStrip(colour: tone.tint) }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if isPinned { actions.background { Palette.surface.ignoresSafeArea() } }
        }
        .background(Palette.surface)
        .background { SwipeBack() }
        .animation(.recolour, value: tone)
        .toolbarVisibility(.hidden, for: .navigationBar)
        if let refresh { page.refreshable { await refresh() } } else { page }
    }

    private var bar: some View {
        HStack(spacing: Space.related) {
            Button { frame.pop() } label: {
                Group {
                    if cancels { Text("Cancel").type(.body).lineLimit(1) } else { Glyph(.back) }
                }
                .foregroundStyle(Palette.text)
                .frame(minWidth: Size.hit, minHeight: Size.hit, alignment: cancels ? .leading : .center)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityLabel(cancels ? "Cancel" : "Back")
            .padding(.leading, cancels ? 0 : -Space.related)
            // The header says it until it's scrolled away.
            Text(title).type(.strong).lineLimit(1).foregroundStyle(Palette.text)
                .opacity(isScrolled ? 1 : 0)
                .animation(.fade, value: isScrolled)
                .frame(maxWidth: .infinity)
                .accessibilityHidden(true)
            Color.clear.frame(width: cancels ? Size.hit : Size.hit - Space.related, height: 0)
        }
        .padding(.top, isLow ? Space.related : 0)
        .frame(minHeight: Size.button)
        .padding(.horizontal, Space.gutter)
    }

    private var actions: some View {
        Group(subviews: foot) { parts in
            if !parts.isEmpty {
                VStack(spacing: Space.item) { parts }
                    .frame(maxWidth: Size.bar)
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, Space.gutter)
                    .padding(.vertical, Space.item)
                    .overlay(alignment: .top) { Palette.divider.frame(height: 1) }
            }
        }
    }
}

/// A page's header: its state, its name, and where it is.
struct PageHead: View {
    var state: (word: String, icon: Icon, tone: Tone)?
    let title: String
    var about: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            if let state {
                HStack(alignment: .top, spacing: Space.related) {
                    Text(verbatim: " ").type(.metaStrong).hidden().frame(width: 20).overlay { Glyph(state.icon, 20) }
                    Text(state.word).type(.metaStrong)
                }
                .foregroundStyle(state.tone.onTint)
                .accessibilityElement(children: .combine)
            }
            Text(title).type(.headline).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
            if let about { Text(about).type(.meta).foregroundStyle(Palette.faint) }
        }
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.related)
        .padding(.bottom, Space.gutter)
    }
}

/// A part of a page, under its own name.
struct PageSection<Content: View>: View {
    let title: String?
    @ViewBuilder let content: Content

    init(_ title: String? = nil, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            if let title {
                Text(title).type(.bold).foregroundStyle(Palette.text).padding(.bottom, Space.related).accessibilityAddTraits(.isHeader)
            }
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.group)
    }
}
