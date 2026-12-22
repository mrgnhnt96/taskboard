import SwiftUI

struct SearchButton: View {
    let from: SearchGroup
    @Environment(Frame.self) private var frame

    var body: some View {
        IconButton(icon: .search, label: "Search") {
            Haptic.press.play()
            frame.open(.search(from))
        }
        .padding(.trailing, -Space.related)
        .accessibilityIdentifier("frame.search")
    }
}

/// Finds a goal, a task or a backlog item by its words or its ref.
struct SearchPage: View {
    let from: SearchGroup
    @Environment(Frame.self) private var frame

    var body: some View { SearchResults(from: from, searching: Searching(settings: frame.settings)) }
}

private struct SearchResults: View {
    let from: SearchGroup
    @State var searching: Searching
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @State private var open: Set<SearchGroup> = []
    @FocusState private var isTyping: Bool

    var body: some View {
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if !searching.silent.isEmpty, searching.words != nil {
                    Notice("Not searched: \(searching.silent.joined(separator: ", ")).", tone: .idle).banner(on: .plain)
                        .padding(.horizontal, Space.gutter).padding(.top, Space.related)
                }
                if let words = searching.words {
                    if !searching.isEmpty {
                        ForEach(SearchGroup.order(from: from), id: \.self) { group($0) }
                    } else if !searching.isLooking, searching.silent.count < frame.shown.count {
                        none(words)
                    }
                } else if searching.isLooking {
                    SkeletonRows()
                } else if !searching.recent.isEmpty {
                    recent
                }
            }
            .padding(.bottom, Space.section)
        }
        .scrollDismissesKeyboard(.immediately)
        .safeAreaInset(edge: .top, spacing: 0) { bar }
        .background(Palette.surface)
        .background { SwipeBack() }
        .task(id: frame.shown.map(\.id)) { searching.follow(frame.shown) }
        .onChange(of: searching.text) { open = [] }
        .onAppear { if searching.text.isEmpty { isTyping = true } }
    }

    private var bar: some View {
        HStack(spacing: 0) {
            BackButton()
            HStack(spacing: Space.related) {
                Glyph(.search, 20).foregroundStyle(Palette.faint)
                TextField("", text: $searching.text, prompt: Text("Goals, tasks, backlog").foregroundStyle(Palette.faint))
                    .type(.body).foregroundStyle(Palette.text)
                    .focused($isTyping)
                    .submitLabel(.search)
                    .textInputAutocapitalization(.never)
                    .autocorrectionDisabled()
                    .accessibilityLabel("Search")
                if !searching.text.isEmpty {
                    Button {
                        searching.text = ""
                        isTyping = true
                    } label: {
                        Glyph(.no, 20).foregroundStyle(Palette.faint).frame(width: Size.hit, height: Size.hit).contentShape(.rect)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Clear")
                }
            }
            .padding(.leading, Space.item)
            .frame(minHeight: Size.hit)
            .background(Palette.sunken, in: .rect(cornerRadius: Radius.control))
            .overlay { RoundedRectangle(cornerRadius: Radius.control).strokeBorder(isTyping ? Palette.link : .clear, lineWidth: 2) }
            .accessibilityIdentifier("search.bar")
        }
        .dynamicTypeSize(...DynamicTypeSize.accessibility2)
        .padding(.horizontal, Space.gutter).padding(.vertical, Space.related)
        .background(Palette.surface)
    }

    @ViewBuilder private var recent: some View {
        GroupHeading(title: "Recent").accessibilityIdentifier("search.recent")
        ForEach(searching.recent, id: \.self) { words in
            Choice(icon: .clock, title: words) { searching.text = words }
        }
    }

    @ViewBuilder private func group(_ group: SearchGroup) -> some View {
        let all = searching.found[group] ?? [], isWhole = open.contains(group) || all.count <= 5
        if !all.isEmpty {
            GroupHeading(title: group.title).accessibilityIdentifier("search.\(group == .issue ? "backlog" : "\(group)s")")
            ForEach(isWhole ? all : Array(all.prefix(4))) { one in
                Button {
                    searching.keep(searching.text)
                    frame.open(WorkPlace(one.mac, one.page))
                } label: {
                    let look = one.look
                    ItemRow(
                        look.icon, look.tone, title: one.hit.title,
                        about: .about(look.word, look.tone, one.hit.goal?.name, one.hit.project, frame.name(of: one.mac)), leads: true
                    )
                    .lineLimit(isLow ? 1 : nil)
                }
                .buttonStyle(.wholeRow)
            }
            if !isWhole { Button("Show \(all.count - 4) more") { open.insert(group) }.buttonStyle(.words).padding(.leading, Space.related) }
        }
    }

    @ViewBuilder private func none(_ words: String) -> some View {
        QuietBlock(title: "Nothing matches “\(words)”" + (frame.only.map { " on \($0.name)" } ?? "")).accessibilityIdentifier("search.none")
        if frame.only != nil { Button("Search every Mac") { frame.show(only: nil) }.buttonStyle(.small).padding(.horizontal, Space.gutter) }
    }
}

extension Searching.Found {
    var page: WorkPlace.Page {
        let ref = hit.ref ?? ""
        return switch SearchGroup(rawValue: hit.kind) {
        case .goal: .goal(ref)
        case .issue: .issue(ref)
        default: .task(ref)
        }
    }

    var look: Appearance {
        switch SearchGroup(rawValue: hit.kind) {
        case .goal:
            hit.state == "done" ? Appearance(word: "Done", icon: .tick, tone: .done)
                : hit.state == "archived" ? Appearance(word: "Archived", icon: .goals, tone: .idle) : Appearance(word: nil, icon: .goals, tone: .idle)
        case .issue:
            Appearance(word: isOpen ? (hit.issueKind ?? .unknown).name : "Closed", icon: (hit.issueKind ?? .unknown).icon, tone: .plain)
        default:
            switch hit.state {
            case "done": Appearance(word: "Done", icon: .tick, tone: .done)
            case "failed": Appearance(word: "Failed", icon: .stop, tone: .failed)
            case "running": Appearance(word: "Working", icon: .work, tone: .working)
            case "needs", "needs_you": Appearance(word: "Needs you", icon: .question, tone: .needs)
            case "queued": Appearance(word: "Queued", icon: .hour, tone: .idle)
            default: Appearance(word: "Planned", icon: .ring, tone: .idle)
            }
        }
    }
}
