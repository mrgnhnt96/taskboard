import SwiftUI

/// The page of one goal, task or backlog item: where it is in the colour of its state, what's known of it, and what can
/// be done about it at the thumb.
struct WorkFrame<Field: View, Content: View>: View {
    let mac: MacStore
    let title: String
    let tone: Tone
    let buttons: [WorkButton]
    let doing: Doing
    /// Stops what's going on. Nil when nothing is.
    var stop: (title: String, press: () -> Void)?
    /// Takes the title's place once that's scrolled away, where the page has more to find than fits.
    var jump: (title: String, press: () -> Void)?
    /// Where to scroll to next.
    var target: Binding<Int?> = .constant(nil)
    let refresh: () async -> Void
    @ViewBuilder let field: Field
    @ViewBuilder let content: Content
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isTitleAway = false

    var body: some View {
        ScrollViewReader { scroll in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 0, pinnedViews: isLow || isLargest ? [] : [.sectionHeaders]) {
                    HStack(alignment: .top, spacing: Space.group) {
                        VStack(alignment: .leading, spacing: 0) { field }.frame(maxWidth: .infinity, alignment: .leading)
                        if isLow { dock.frame(width: 300).padding(.trailing, Space.gutter) }
                    }
                    .background { tone.tint.padding(.top, -1000).padding(.horizontal, -200) }
                    content
                }
                .padding(.bottom, Space.section)
            }
            .onChange(of: target.wrappedValue) { _, place in
                guard let place else { return }
                withAnimation(.move.still(reduceMotion)) { scroll.scrollTo(place, anchor: .top) }
                target.wrappedValue = nil
            }
        }
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 40 } action: { _, isAway in isTitleAway = isAway }
        .refreshable { await refresh() }
        .safeAreaInset(edge: .top, spacing: 0) { bar }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if !isLow, hasDock {
                dock.frame(maxWidth: Size.bar)
                    .padding(.horizontal, Space.gutter).padding(.vertical, Space.item)
                    .frame(maxWidth: .infinity)
                    .background { Palette.surface.ignoresSafeArea() }
                    .overlay(alignment: .top) { Palette.divider.frame(height: 1) }
            }
        }
        .background(Palette.surface)
        .background { SwipeBack() }
        .animation(.recolour, value: tone)
        .animation(.move.still(reduceMotion), value: doing.trouble)
        .animation(.move.still(reduceMotion), value: buttons.map(\.id))
    }

    private var bar: some View {
        HStack(spacing: Space.related) {
            BackButton()
            Group {
                if isTitleAway, let jump {
                    Button(action: jump.press) {
                        HStack(spacing: Space.inside) {
                            Text(jump.title)
                            Glyph(.down, 16)
                        }
                    }
                    .buttonStyle(.words)
                    .accessibilityIdentifier("goal.tasks.jump")
                } else {
                    Text(title).type(.strong).foregroundStyle(Palette.text).lineLimit(1)
                        .opacity(isTitleAway ? 1 : 0)
                        .accessibilityHidden(true)
                }
            }
            .frame(maxWidth: .infinity)
            if let stop {
                Button(stop.title, action: stop.press).buttonStyle(Pill(look: .small, isOnTint: true)).disabled(!mac.isConnected || doing.isBusy)
            } else {
                // As wide as the back button, so the title is in the middle.
                Color.clear.frame(width: Size.hit - Space.related, height: 1)
            }
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .animation(.fade, value: isTitleAway)
        .padding(.horizontal, Space.gutter)
        .frame(minHeight: Size.button)
        .background { (isTitleAway ? Palette.surface : tone.tint).ignoresSafeArea() }
    }

    private var hasDock: Bool { !buttons.isEmpty || doing.trouble != nil || lost != nil }
    private var lost: String? { buttons.contains { !$0.opens } || stop != nil ? Lost.item(on: mac.reading) : nil }

    private var dock: some View {
        VStack(spacing: Space.item) {
            if let lost { LostItem(mac: mac, words: lost) } else { TroubleNotice(doing: doing) }
            if !buttons.isEmpty {
                ButtonRow {
                    ForEach(shown) { one in
                        Button(action: one.press) {
                            HStack(spacing: Space.related) {
                                if one.face { Glyph(.face, 20) }
                                Text(one.title)
                            }
                        }
                        .buttonStyle(Pill(look: one.isMain ? .main : .quiet, isOnTint: isLow))
                        .disabled(!one.opens && (!mac.isConnected || doing.isBusy))
                        .accessibilityHint(one.face ? "Asks for Face ID" : "")
                    }
                }
                .dynamicTypeSize(...DynamicTypeSize.accessibility1)
            }
        }
        .padding(.vertical, isLow ? Space.item : 0)
    }

    /// Sideways with the largest text there's only room for the one that matters.
    private var shown: [WorkButton] { isLow && isLargest ? buttons.filter(\.isMain) : buttons }
}

/// Why nothing can be sent now, with the one thing that may help.
private struct LostItem: View {
    let mac: MacStore
    let words: String
    @Environment(\.openURL) private var openURL

    var body: some View {
        Notice(words, tone: .idle) {
            if case .link(.unreachable(.noPermission)) = mac.state {
                Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
            } else {
                Button("Try again") { mac.tryNow() }
            }
        }
        .buttonStyle(.words)
    }
}

/// What the owner asked for didn't happen.
struct TroubleNotice: View {
    let trouble: Doing.Trouble?
    let retry: () -> Void

    init(_ trouble: Doing.Trouble?, retry: @escaping () -> Void) {
        self.trouble = trouble
        self.retry = retry
    }

    init(doing: Doing) { self.init(doing.trouble) { doing.again() } }

    var body: some View {
        if let trouble {
            Notice(trouble.words, tone: trouble.again == nil ? .idle : .failed, icon: trouble.again == nil ? .mac : .stop) {
                if let again = trouble.again { Button(again, action: retry) }
            }
            .buttonStyle(.words)
            .transition(.opacity)
            .onAppear { AccessibilityNotification.Announcement(trouble.words).post() }
        }
    }
}

/// The top of a page: its state, name and place.
struct WorkField<Under: View>: View {
    let look: Appearance
    var count: String?
    let title: String
    var sentence: String?
    let meta: String
    @ViewBuilder let under: Under

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            HStack(spacing: Space.related) {
                Glyph(look.icon, 20)
                Text(look.word ?? "").type(.metaStrong)
                Spacer(minLength: Space.related)
                if let count { Text(count).type(.meta) }
            }
            .foregroundStyle(look.tone.onTint)
            .accessibilityElement(children: .combine)
            Text(title).type(.title).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
            if let sentence, !sentence.isEmpty { Text(.said(sentence)).type(.body).foregroundStyle(Palette.prose) }
            VStack(alignment: .leading, spacing: 0) {
                Text(meta).type(.meta).foregroundStyle(Palette.faint)
                under
            }
        }
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.related)
        .padding(.bottom, Space.gutter)
    }
}

/// A part of a page under its own heading.
struct WorkPart<Content: View>: View {
    let title: String
    let id: String
    @ViewBuilder let content: Content

    init(_ title: String, id: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.id = id
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            GroupHeading(title: title)
            content
        }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(id)
    }
}

/// Text that may be long. The Mac cuts it at 4,000 characters; the rest is read when it's asked for.
struct FoldedText: View {
    let mac: MacStore
    let ref: String
    let field: String
    let text: String
    let isCut: Bool
    var isMono = false
    @State private var isOpen = false
    @State private var rest = ""
    @State private var isReading = false
    @State private var hasFailed = false

    private var isLong: Bool { isCut || text.count > 260 }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(text + rest).type(isMono ? .ref : .body).foregroundStyle(Palette.prose)
                .lineLimit(isLong && !isOpen ? 5 : nil)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
            if isLong && !isOpen || hasFailed {
                Button(isReading ? "Reading…" : hasFailed ? "Not all read. Try again" : "Read the rest") { Task { await open() } }
                    .buttonStyle(.words).padding(.leading, -Space.related).disabled(isReading)
            }
        }
    }

    private func open() async {
        guard isCut else { return isOpen = true }
        isReading = true
        hasFailed = false
        defer { (isReading, isOpen) = (false, true) }
        var next: Int? = (text + rest).unicodeScalars.count
        while let from = next {
            do throws(MacError) {
                let more = try await mac.read(.text(of: ref, field: field, from: from))
                rest += more.text
                next = more.next
            } catch {
                return hasFailed = true
            }
        }
    }
}

/// A block of what a machine or an agent said, set apart from the page.
struct Sunken: ViewModifier {
    func body(content: Content) -> some View {
        content.padding(Space.item).background(Palette.sunken, in: .rect(cornerRadius: Radius.control)).padding(.horizontal, Space.gutter)
    }
}

/// Attachments, a page at a time. A web page opens in the browser, and a file kept on the Mac over this page.
struct AttachmentRows: View {
    let mac: MacStore
    let list: Listing<Attachment>
    let file: AttachedFile
    let clock: MacClock
    @Environment(\.openURL) private var openURL

    var body: some View {
        if list.rows.isEmpty {
            if list.isLoaded { QuietBlock(title: "No attachments") } else { SkeletonRows(count: 2) }
        }
        ForEach(list.rows) { one in
            let row = HStack(alignment: .top, spacing: Space.item) {
                LineGlyph(one.kind == "design" ? .design : .doc, .strong).foregroundStyle(Palette.faint)
                VStack(alignment: .leading, spacing: 0) {
                    Text(one.title).type(.strong).foregroundStyle(Palette.text)
                    Text("\(Self.name(one.kind)) · \(file.opening == one.id ? "Opening…" : Lost.time(one.at, now: clock.now, calendar: clock.calendar))").type(.meta).foregroundStyle(Palette.faint)
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                if one.link != nil || one.file != nil { Glyph(one.link != nil ? .open : .go, 20).foregroundStyle(Palette.faint) }
            }
            .padding(.horizontal, Space.gutter).padding(.vertical, Space.item)
            if let link = one.link {
                Button { openURL(link) } label: { row }.buttonStyle(.wholeRow).accessibilityHint("Opens in the browser")
            } else if let target = one.file {
                Button { file.open(one, at: target, on: mac) } label: { row }.buttonStyle(.wholeRow)
                if let trouble = file.trouble, trouble.of == one.id {
                    TroubleNotice(trouble.what) { file.open(one, at: target, on: mac) }
                        .padding(.horizontal, Space.gutter).padding(.bottom, Space.item)
                }
            } else { row }
        }
        if list.hasMore { SkeletonRows(count: 1).task(id: list.rows.count) { await list.more() } }
    }

    static func name(_ kind: String) -> String {
        switch kind {
        case "design": "Design"
        case "proposal": "Proposal"
        case "results": "Results"
        case "evidence": "Proof"
        default: "Document"
        }
    }
}

extension Attachment {
    /// Only what a browser can open: a file on the Mac needs a signed request.
    var link: URL? { url.flatMap(URL.init(string:)).flatMap { ["https", "http"].contains($0.scheme) ? $0 : nil } }
}
