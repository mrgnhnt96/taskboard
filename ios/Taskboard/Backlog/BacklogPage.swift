import SwiftUI

/// An item this iPhone dropped, which can be reopened for the rest of the day.
struct DroppedIssue: Codable, Identifiable, Equatable {
    /// The Mac's id.
    let mac: String
    let issue: IssueRow
    let at: Date
    var id: String { "\(mac) \(issue.ref)" }
}

extension Frame {
    /// An item was dropped here: it can be taken back at once, or later from the backlog.
    func dropped(_ issue: IssueRow, on mac: MacStore, _ doing: Doing) {
        let one = DroppedIssue(mac: mac.id, issue: issue, at: .now)
        dropped.removeAll { $0.id == one.id }
        dropped.insert(one, at: 0)
        guard mac.canReopenIssues else { return }
        offer(Undo(text: "“\(issue.title)” dropped") { self.reopen(one, on: mac, doing) })
    }

    func reopen(_ one: DroppedIssue, on mac: MacStore, _ doing: Doing) {
        doing.perform(.reopen, on: mac) { .reopenIssue(one.issue.ref) } then: { _ in self.dropped.removeAll { $0.id == one.id } }
    }
}

extension MacStore {
    /// Macs from before it could be done don't say so.
    var canReopenIssues: Bool { mac?.features.contains("reopen") ?? false }
}

extension IssueRow.Kind {
    var name: String {
        switch self {
        case .bug: "Bug"
        case .gap: "Gap"
        case .follow: "Follow-up"
        case .clean: "Clean-up"
        case .unknown: "Item"
        }
    }

    var icon: Icon {
        switch self {
        case .bug: .bug
        case .gap: .gap
        case .follow: .follow
        case .clean: .clean
        case .unknown: .backlog
        }
    }
}

/// The way from the Ideas tab to the backlog.
struct BacklogLine: View {
    @Environment(Frame.self) private var frame
    @State private var items = Together<IssueRow>({ $0.backlog() }) { $0.createdAt > $1.createdAt }

    var body: some View {
        let count = items.total
        Button { frame.open(.backlog) } label: {
            ItemRow(
                .backlog, .idle, title: "Backlog", about: Text(count > 0 ? "\(count) open" : items.isUnknown ? "Not read yet" : "Nothing open"), leads: true
            )
        }
        .buttonStyle(.wholeRow)
        .accessibilityIdentifier("ideas.row-backlog")
        .following(items)
    }
}

/// What agents found and left for later.
struct BacklogPage: View {
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @State private var items = Together<IssueRow>({ $0.backlog() }) { $0.createdAt > $1.createdAt }
    @State private var projects = Together<Project>({ $0.projects() }) { $0.name < $1.name }
    @State private var project: String?
    @State private var showsDropped = false
    /// Undo and Reopen, which have no row of their own.
    @State private var doing = Doing()

    var body: some View {
        let rows = items.rows.filter { project == nil || $0.item.project == project }
        ScrollView {
            LazyVStack(alignment: .leading, spacing: 0) {
                if isLow || isLargest { header }
                ForEach(frame.lost) { LostBanner(lost: $0, tone: .plain).padding(.horizontal, Space.gutter).padding(.bottom, Space.related) }
                ProjectFilter(project: $project, projects: projects, id: "backlog.filter")
                TroubleNotice(doing: doing).padding(.horizontal, Space.gutter)
                UnreadMacs(items.unreadable, retry: items.refresh)
                if project != nil {
                    ForEach(rows) { line($0) }
                } else {
                    let groups = Dictionary(grouping: rows, by: \.item.project)
                    ForEach(groups.keys.sorted(), id: \.self) { name in
                        GroupHeading(title: name)
                        ForEach(groups[name] ?? []) { line($0) }
                    }
                }
                More(list: items)
                if rows.isEmpty, !items.hasMore { nothing }
                dropped
            }
            .padding(.bottom, Space.section)
        }
        .refreshable { await items.refresh() }
        .safeAreaInset(edge: .top, spacing: 0) { if !isLow, !isLargest { header.background(Palette.surface) } else { StatusStrip(colour: Palette.surface) } }
        .background(Palette.surface)
        .background { SwipeBack() }
        .following(items).following(projects)
        .onAppear { frame.isOnBacklog = true }
        .onDisappear { frame.isOnBacklog = false }
    }

    private var header: some View {
        let title = HStack(spacing: 0) {
            BackButton()
            Text("Backlog").type(.headline).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        let buttons = HStack(spacing: Space.related) {
            SearchButton(from: .issue)
            MacsButton()
        }
        // A Mac's name isn't cut while there's a line for it.
        return ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.related) {
                title
                buttons
            }
            VStack(alignment: .leading, spacing: 0) {
                title
                buttons
            }
            .padding(.bottom, Space.related)
        }
        .frame(minHeight: Size.button)
        .padding(.horizontal, Space.gutter)
    }

    private func line(_ one: Together<IssueRow>.Placed) -> some View { IssueLine(issue: one.item, mac: one.mac) }

    @ViewBuilder private var nothing: some View {
        if items.isLoading {
            SkeletonRows()
        } else if items.isUnknown {
            QuietBlock(title: "Nothing read yet")
        } else if let project {
            NoneHere(title: "No open items in \(project)" + (frame.only.map { " on \($0.name)" } ?? "")) { self.project = nil }
        } else {
            QuietBlock(title: "Nothing in the backlog", text: "Follow-ups and bugs that agents find land here.")
                .accessibilityIdentifier("backlog.empty")
        }
    }

    @ViewBuilder private var dropped: some View {
        let today = frame.dropped.compactMap { one in
            frame.shown.first { $0.id == one.mac && $0.canReopenIssues }.map { (mac: $0, one: one) }
        }
        .filter { Calendar.current.isDateInToday($0.one.at) && (project == nil || $0.one.issue.project == project) }
        if !today.isEmpty {
            Button { showsDropped.toggle() } label: {
                HStack(spacing: Space.related) {
                    Text("Dropped today").type(.bold).foregroundStyle(Palette.text)
                    Glyph(.go, 16).foregroundStyle(Palette.faint).rotationEffect(.degrees(showsDropped ? 90 : 0))
                }
                .frame(maxWidth: .infinity, minHeight: Size.button, alignment: .leading)
                .padding(.horizontal, Space.gutter)
            }
            .buttonStyle(.wholeRow)
            .accessibilityHint(showsDropped ? "Hides them" : "Shows them")
            .accessibilityIdentifier("backlog.closed")
            if showsDropped {
                ForEach(today, id: \.one.id) { mac, one in
                    HStack(spacing: Space.item) {
                        Text(one.issue.title).type(.body).foregroundStyle(Palette.prose).frame(maxWidth: .infinity, alignment: .leading)
                        Button("Reopen") { frame.reopen(one, on: mac, doing) }.buttonStyle(.small).disabled(doing.isBusy || !mac.isConnected)
                    }
                    .padding(.horizontal, Space.gutter).padding(.vertical, Space.related)
                }
            }
        }
    }
}

/// An item in the backlog. Swiping it left shows Drop.
private struct IssueLine: View {
    let issue: IssueRow
    let mac: MacStore
    @Environment(Frame.self) private var frame
    @State private var doing = Doing()

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            ScrollView(.horizontal) {
                HStack(spacing: 0) {
                    WorkLink(mac, .issue(issue.ref)) {
                        ItemRow(
                            issue.kind.icon, .plain, title: issue.title,
                            about: .about(nil, .plain, issue.kind.name, Ago.words(issue.createdAt, .now), frame.name(of: mac)), leads: true
                        )
                    }
                    .containerRelativeFrame(.horizontal)
                    .accessibilityAction(named: "Drop") { drop() }
                    Button(action: drop) {
                        Text("Drop").type(.bold).foregroundStyle(Tone.idle.onTint)
                            .frame(width: 96).frame(maxHeight: .infinity)
                            .background(Tone.idle.tint)
                    }
                    .buttonStyle(.plain)
                    .disabled(doing.isBusy || !mac.isConnected)
                    // VoiceOver has it as the row's own action.
                    .accessibilityHidden(true)
                }
                .fixedSize(horizontal: false, vertical: true)
                .scrollTargetLayout()
            }
            .scrollIndicators(.hidden)
            .scrollTargetBehavior(.viewAligned)
            // Sideways it would draw on past the row, under the tabs.
            .clipped()
            TroubleNotice(doing: doing).padding(.horizontal, Space.gutter)
        }
        .accessibilityIdentifier("backlog.row-item")
    }

    private func drop() {
        doing.perform(.drop, on: mac) { .dropIssue(issue.ref) } then: { _ in frame.dropped(issue, on: mac, doing) }
    }
}
