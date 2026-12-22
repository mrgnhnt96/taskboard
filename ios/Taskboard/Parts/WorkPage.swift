import SwiftUI

/// What the top of a thing's own page says of it.
struct WorkHead: Equatable {
    var icon: Icon
    var state: String
    var tone: Tone
    var title: String
    /// What the bar calls it once the title has scrolled away. Without it, its title.
    var bar: String?
    /// The owner's own words about it.
    var detail: String?
    var about: String
}

/// One thing's own page: what it is and how it is at the top, all of it below, and what can be done with it at the bottom.
struct WorkPage<Under: View, Content: View, Actions: View>: View {
    /// Nil while it hasn't been read.
    let head: WorkHead?
    let refresh: () async -> Void
    var more: (() -> Void)?
    /// Where an iPhone on its side has no room for the buttons over the keyboard, this one goes in the bar.
    var whileTyping: (label: String, isOff: Bool, act: () -> Void)?
    /// Runs along the bottom edge of the head.
    @ViewBuilder let under: Under
    @ViewBuilder let content: Content
    /// Nothing in it, no bar at the bottom.
    @ViewBuilder let actions: Actions

    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isPastTitle = false
    @AccessibilityFocusState private var isOnTitle: Bool

    private var tone: Tone { head?.tone ?? .plain }

    var body: some View {
        // Where the screen is short of height, the bar scrolls away. The largest text takes the buttons along too.
        let isPinned = !isLow && !isLargest
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    if !isPinned { bar }
                    heading
                    under
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .background { tone.tint.padding(.top, -1000).padding(.horizontal, -200) }
                content
                if isLargest { foot }
            }
        }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 64 } action: { _, isPast in
            withAnimation(.fade) { isPastTitle = isPast }
        }
        .refreshable { await refresh() }
        .scrollDismissesKeyboard(.interactively)
        .safeAreaInset(edge: .top, spacing: 0) {
            if isPinned { bar.background { tone.tint.ignoresSafeArea() } } else { StatusStrip(colour: tone.tint) }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if !isLargest, !(isLow && whileTyping != nil) { foot }
        }
        .background(Palette.surface)
        .background { SwipeBack() }
        .toolbarVisibility(.hidden, for: .navigationBar)
        .toolbarVisibility(.hidden, for: .tabBar)
        .animation(.recolour, value: tone)
        .animation(.move.still(reduceMotion), value: frame.undos.map(\.id))
        .onAppear { isOnTitle = true }
    }

    private var bar: some View {
        HStack(spacing: Space.related) {
            Button { frame.pop() } label: { square(.back) }.accessibilityLabel("Back").padding(.leading, -Space.related)
            Text(head?.bar ?? head?.title ?? "").type(.strong).lineLimit(1).foregroundStyle(Palette.text)
                .opacity(isPastTitle ? 1 : 0)
                .frame(maxWidth: .infinity)
                .accessibilityHidden(true)
            if isLow, let whileTyping {
                Button(whileTyping.label, action: whileTyping.act).buttonStyle(Pill(look: .bar)).disabled(whileTyping.isOff)
            } else if let more {
                Button {
                    Haptic.press.play()
                    more()
                } label: { square(.more) }.accessibilityLabel("More").padding(.trailing, -Space.related)
            } else {
                Color.clear.frame(width: Size.hit - Space.related, height: 0)
            }
        }
        .buttonStyle(.plain)
        .padding(.top, isLow ? Space.related : 0)
        .frame(minHeight: Size.button)
        .padding(.horizontal, Space.gutter)
    }

    private func square(_ icon: Icon) -> some View {
        Glyph(icon).foregroundStyle(Palette.text).frame(width: Size.hit, height: Size.hit).contentShape(.rect)
    }

    @ViewBuilder private var heading: some View {
        Group {
            if let head {
                VStack(alignment: .leading, spacing: Space.related) {
                    HStack(alignment: .top, spacing: Space.related) {
                        LineGlyph(head.icon, .metaStrong)
                        Text(head.state).type(.metaStrong)
                    }
                    .foregroundStyle(head.tone.onTint)
                    .accessibilityElement(children: .combine)
                    .accessibilityAddTraits(.updatesFrequently)
                    Text(head.title).type(.title).foregroundStyle(Palette.text).lineLimit(isLargest ? nil : 6)
                        .accessibilityAddTraits(.isHeader)
                        .accessibilityFocused($isOnTitle)
                    if let detail = head.detail { Text(.said(detail)).type(.body).foregroundStyle(Palette.prose) }
                    Text(head.about).type(.meta).foregroundStyle(Palette.faint)
                }
            } else {
                SkeletonLines(widths: [0.3, 0.9, 0.6])
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.top, Space.related)
        .padding(.horizontal, Space.gutter)
        .padding(.bottom, Space.gutter)
    }

    private var foot: some View {
        VStack(spacing: 0) {
            if let undo = frame.undos.last {
                UndoBar(undo: undo) { withAnimation(.move.still(reduceMotion)) { frame.drop(undo) } }
                    .id(undo.id)
                    .padding(.horizontal, Space.gutter)
                    .padding(.bottom, Space.related)
                    .transition(.rise(reduceMotion))
            }
            Group(subviews: actions) { parts in
                if !parts.isEmpty {
                    VStack(alignment: .leading, spacing: Space.item) { parts }
                        .padding(.top, isLow ? Space.related : Space.item)
                        .padding(.bottom, Space.item)
                        .padding(.horizontal, Space.gutter)
                        .frame(maxWidth: .infinity)
                        .background { Palette.surface.ignoresSafeArea(edges: .bottom) }
                        .overlay(alignment: .top) { Palette.divider.frame(height: 1) }
                }
            }
        }
    }
}

/// A part of a page under its own heading.
struct WorkSection<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            Text(title).type(.bold).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
            VStack(alignment: .leading, spacing: 0) { content }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// A line that opens to say more.
struct OpeningRow<Lead: View, More: View>: View {
    let title: String
    @ViewBuilder let lead: Lead
    @ViewBuilder let more: More
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isOpen = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Button {
                withAnimation(.move.still(reduceMotion)) { isOpen.toggle() }
            } label: {
                HStack(spacing: Space.item) {
                    lead
                    Text(title).type(.body).foregroundStyle(Palette.prose).multilineTextAlignment(.leading)
                        .frame(maxWidth: .infinity, alignment: .leading)
                    Glyph(.down, 16).foregroundStyle(Palette.faint).rotationEffect(.degrees(isOpen ? 180 : 0))
                }
                .padding(.vertical, Space.related)
                .frame(minHeight: Size.hit)
            }
            .buttonStyle(.wholeRow)
            .accessibilityHint(isOpen ? "Shows less" : "Shows more")
            if isOpen { more.padding(.bottom, Space.item).transition(.rise(reduceMotion)) }
        }
    }
}

/// Why nothing can be sent to a thing's Mac now.
struct MacNotice: View {
    let mac: MacStore
    @Environment(Frame.self) private var frame
    @Environment(\.openURL) private var openURL

    var body: some View {
        let lost = Lost.about([mac.reading], offersTailscale: false).first
        if let words = Lost.item(on: mac.reading) {
            Notice(words, tone: lost?.tone ?? .failed) {
                switch lost?.way {
                case .settings: Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
                case let .connectAgain(name): Button("Connect again") { frame.connect(again: name) }
                case .tryAgain: Button(lost?.isTrying == true ? "Trying…" : "Try again") { mac.tryNow() }.disabled(lost?.isTrying == true)
                case .tailscale, .some(.none), nil: EmptyView()
                }
            }
            .buttonStyle(.words)
            .accessibilityElement(children: .contain)
        }
    }
}

/// Where words will be.
struct SkeletonLines: View {
    let widths: [Double]

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            ForEach(widths.indices, id: \.self) { place in
                RoundedRectangle(cornerRadius: Radius.tag).fill(Palette.divider).frame(height: 20)
                    .containerRelativeFrame(.horizontal, alignment: .leading) { width, _ in (width - Space.gutter * 2) * widths[place] }
            }
        }
        .accessibilityElement()
        .accessibilityLabel("Loading")
    }
}

/// Keeps what scrolls from showing behind the clock, on a page whose bar scrolls away.
struct StatusStrip: View {
    let colour: Color

    var body: some View {
        Color.clear.frame(height: 0).frame(maxWidth: .infinity).background { colour.ignoresSafeArea() }
    }
}

/// Without a navigation bar, iOS turns off going back with a swipe. This turns it on again, from the edge and from
/// anywhere on the page.
struct SwipeBack: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> Page { Page() }
    func updateUIViewController(_ page: Page, context: Context) {}

    final class Page: UIViewController, UIGestureRecognizerDelegate {
        /// Each swipe with the system's own delegate, which gets it back when this page goes.
        private var swipes: [(swipe: UIGestureRecognizer, system: (any UIGestureRecognizerDelegate)?)] = []

        override func viewDidAppear(_ animated: Bool) {
            super.viewDidAppear(animated)
            guard swipes.isEmpty, let pages = navigationController else { return }
            swipes = [pages.interactivePopGestureRecognizer, pages.interactiveContentPopGestureRecognizer].compactMap(\.self).map { swipe in
                // What stood here before, such as the page while it was being read, may not have gone yet.
                let before = (swipe.delegate as? Page)?.swipes.first { $0.swipe === swipe }
                return (swipe, before.map(\.system) ?? swipe.delegate)
            }
            for (swipe, _) in swipes { swipe.delegate = self }
        }

        override func viewWillDisappear(_ animated: Bool) {
            super.viewWillDisappear(animated)
            for (swipe, system) in swipes where swipe.delegate === self { swipe.delegate = system }
            swipes = []
        }

        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            guard let pages = navigationController else { return false }
            return pages.viewControllers.count > 1 && pages.transitionCoordinator == nil
        }
    }
}
