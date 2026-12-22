import SwiftUI

/// A tab's own page: its name, the Macs it's about, what's wrong with them, and its contents.
struct TabPage<Content: View>: View {
    let tab: TabPlace
    /// The header takes the colour of what waits. Plain when nothing does.
    let tone: Tone
    let refresh: () async -> Void
    @ViewBuilder let content: Content
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var position = ScrollPosition(edge: .top)
    @AccessibilityFocusState private var isOnTitle: Bool

    init(_ tab: TabPlace, tone: Tone = .plain, refresh: @escaping () async -> Void, @ViewBuilder content: () -> Content) {
        self.tab = tab
        self.tone = tone
        self.refresh = refresh
        self.content = content()
    }

    var body: some View {
        // Where the screen is short of height, the header scrolls away.
        let isPinned = !isLow && !isLargest, lost = frame.lost
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    if !isPinned { header }
                    if !lost.isEmpty {
                        VStack(spacing: Space.related) {
                            ForEach(lost) { LostBanner(lost: $0, tone: tone) }
                        }
                        .padding(.horizontal, Space.gutter)
                        .padding(.top, Space.related)
                        .padding(.bottom, Space.gutter)
                        .transition(.opacity)
                    }
                }
                .frame(maxWidth: .infinity)
                // Up behind the status bar, and further when the page is pulled down.
                .background { tone.tint.padding(.top, -1000).padding(.horizontal, -200) }
                content
            }
            .animation(.move.still(reduceMotion), value: lost)
        }
        .scrollPosition($position)
        .refreshable { await refresh() }
        .safeAreaInset(edge: .top, spacing: 0) {
            if isPinned { header.background { tone.tint.ignoresSafeArea() } } else { StatusStrip(colour: tone.tint) }
        }
        .background(Palette.surface)
        .animation(.recolour, value: tone)
        .onChange(of: frame.tops[tab]) { withAnimation(.move.still(reduceMotion)) { position.scrollTo(edge: .top) } }
        .onChange(of: frame.tab) { if frame.tab == tab { isOnTitle = true } }
    }

    /// Where goals, tasks and the backlog are, so is finding one.
    @ViewBuilder private var search: some View {
        if tab == .goals { SearchButton(from: .goal) }
    }

    private var header: some View {
        let title = Text(tab.title).type(.headline).foregroundStyle(Palette.text)
            .accessibilityAddTraits(.isHeader)
            .accessibilityFocused($isOnTitle)
        return Group {
            if isLargest {
                VStack(alignment: .leading, spacing: Space.related) {
                    title
                    HStack(spacing: Space.related) {
                        search
                        MacsButton()
                    }
                }
                .padding(.bottom, Space.related)
            } else {
                HStack(spacing: Space.item) {
                    title.fixedSize(horizontal: true, vertical: false).frame(maxWidth: .infinity, alignment: .leading)
                    HStack(spacing: Space.related) {
                        search
                        MacsButton()
                    }
                    .layoutPriority(1)
                }
            }
        }
        .padding(.top, isLow ? Space.related : 0)
        .frame(maxWidth: .infinity, minHeight: Size.button, alignment: .leading)
        .padding(.horizontal, Space.gutter)
    }
}

/// Which Macs the tabs are about. With one Mac there's nothing to say but that it's there.
struct MacsButton: View {
    @Environment(Frame.self) private var frame
    @Environment(\.isLargest) private var isLargest

    var body: some View {
        let isMany = frame.macs.all.count > 1, name = frame.only?.name ?? (isMany ? "All Macs" : frame.macs.all.first?.name ?? "Mac")
        Button {
            Haptic.press.play()
            frame.sheet = .macs
        } label: {
            HStack(spacing: Space.related) {
                Glyph(.mac, 20)
                if isMany {
                    Text(name).lineLimit(isLargest ? 2 : 1)
                    Glyph(.down, 16)
                }
            }
        }
        .buttonStyle(.onBar)
        .accessibilityLabel(name)
        .accessibilityHint("Chooses a Mac or connects another")
    }
}

/// Says whose list isn't on the screen because it couldn't be read.
struct UnreadMacs: View {
    let macs: [MacStore]
    let retry: () async -> Void

    /// Each Mac once, whichever of the lists it is.
    init(_ macs: [MacStore], retry: @escaping () async -> Void) {
        self.macs = macs.reduce(into: []) { all, mac in if !all.contains(where: { $0 === mac }) { all.append(mac) } }
        self.retry = retry
    }

    var body: some View {
        ForEach(macs, id: \.id) { mac in
            Notice("The list on \(mac.name) can’t be read.", tone: .failed, icon: .stop) { Button("Try again") { Task { await retry() } } }
                .buttonStyle(.words)
                .banner(on: .plain)
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.related)
        }
    }
}

/// Says which Macs are lost, with the one thing that may help.
struct LostBanner: View {
    let lost: Lost
    let tone: Tone
    @Environment(Frame.self) private var frame
    @Environment(\.openURL) private var openURL

    var body: some View {
        Notice(lost.words, tone: lost.tone, isStacked: lost.way == .tailscale) {
            switch lost.way {
            case let .tryAgain(ids):
                Button(lost.isTrying ? "Trying…" : "Try again") { frame.tryAgain(ids) }.disabled(lost.isTrying)
            case .settings:
                Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
            case .tailscale:
                Button("Set up Tailscale") { frame.sheet = .reach }
                Button("Not now") { frame.tailscaleWasOffered() }
            case let .connectAgain(name):
                Button("Connect again") { frame.connect(again: name) }
            case .none: EmptyView()
            }
        }
        .buttonStyle(.words)
        .banner(on: tone)
        .accessibilityElement(children: .contain)
    }
}
