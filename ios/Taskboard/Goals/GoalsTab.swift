import SwiftUI

struct GoalsTab: View {
    @Environment(Frame.self) private var frame
    @State private var running = Together<GoalRow>({ $0.goals(.running) }) { $0.updatedAt > $1.updatedAt }
    @State private var ready = Together<GoalRow>({ $0.goals(.ready) }) { $0.updatedAt > $1.updatedAt }
    @State private var finished = Together<GoalRow>({ $0.goals(.finished) }) { $0.updatedAt > $1.updatedAt }
    @State private var projects = Together<Project>({ $0.projects() }) { $0.name < $1.name }
    /// Says what a goal is stuck on.
    @State private var needs = Together<NeedsItem>({ $0.needs() }) { $0.at < $1.at }
    @State private var project: String?
    @State private var showsOlder = false

    var body: some View {
        let groups = grouped
        TabPage(.goals, refresh: refresh) {
            LimitBanner()
            UnreadMacs([running, ready, finished].flatMap(\.unreadable), retry: refresh)
            ProjectFilter(project: $project, projects: projects, id: "goals.filter")
            ForEach(GoalStanding.Group.allCases, id: \.self) { group in
                let rows = groups[group] ?? [], isFolded = group == .finished && !showsOlder
                if !rows.isEmpty {
                    GroupHeading(title: group.title).accessibilityIdentifier("goals.\(group)")
                    ForEach(isFolded ? Array(rows.prefix(3)) : rows) { one in
                        WorkLink(one.mac, .goal(one.goal.ref)) {
                            GoalLine(goal: one.goal, standing: one.standing, clock: one.mac.clock, showsProject: project == nil, mac: frame.name(of: one.mac))
                        }
                        .accessibilityIdentifier("goals.row-goal")
                    }
                    if group == .finished {
                        let older = max(finished.total, rows.count) - 3
                        if isFolded, older > 0 {
                            Button("Show \(older) older") { showsOlder = true }.buttonStyle(.words).padding(.leading, Space.related)
                        } else if !isFolded { More(list: finished) }
                    }
                }
                if group == .running { More(list: running) }
                if group == .ready { More(list: ready) }
            }
            if groups.isEmpty { nothing }
        }
        .following(running).following(ready).following(finished).following(projects).following(needs)
        .onChange(of: project) { showsOlder = false }
    }

    @ViewBuilder private var nothing: some View {
        let all = [running, ready, finished]
        if all.contains(where: \.isLoading) {
            SkeletonRows()
        } else if all.contains(where: \.hasMore) {
            // The project's goals may be on a later page.
            More(list: finished)
        } else if all.contains(where: \.isUnknown) {
            QuietBlock(title: "Nothing read yet")
        } else if let project {
            NoneHere(title: "No goals in \(project)" + (frame.only.map { " on \($0.name)" } ?? "")) { self.project = nil }
        } else {
            QuietBlock(title: "No goals yet", text: "Goals group tasks that run in order.")
            Button("New goal") { frame.write(.goal) }.buttonStyle(.words).padding(.leading, Space.related)
                .accessibilityIdentifier("goals.empty")
        }
    }

    private struct Placed: Identifiable {
        let mac: MacStore
        let goal: GoalRow
        let standing: GoalStanding
        var id: String { "\(mac.id) \(goal.ref)" }
    }

    private var grouped: [GoalStanding.Group: [Placed]] {
        let waiting = Dictionary(grouping: needs.rows) { $0.mac.id }.mapValues { $0.map(\.item) }, isKnown = !needs.isUnknown && !needs.hasMore
        let all = (running.rows + ready.rows + finished.rows).filter { project == nil || $0.item.project == project }.map { one in
            Placed(mac: one.mac, goal: one.item, standing: GoalStanding(one.item, needs: isKnown ? waiting[one.mac.id] ?? [] : waiting[one.mac.id]))
        }
        return Dictionary(grouping: all, by: \.standing.group)
    }

    private func refresh() async {
        for one in [running, ready, finished] { await one.refresh() }
        await needs.refresh()
    }
}

/// Reads the next page once it's on the screen.
struct More<Item: Row>: View {
    let list: Together<Item>

    var body: some View {
        if list.hasMore { SkeletonRows(count: 1).task(id: list.rows.count) { await list.more() } }
    }
}

struct GoalLine: View {
    let goal: GoalRow
    let standing: GoalStanding
    let clock: MacClock
    let showsProject: Bool
    let mac: String?
    @Environment(\.isLargest) private var isLargest

    var body: some View {
        let look = standing.look(goal, clock), isDone = standing.state == .done, isLive = standing.group == .stuck || standing.group == .running
        let meta = [isDone ? goal.finishedAt.map { Lost.time($0, now: clock.now, calendar: clock.calendar) } : nil, showsProject ? goal.project : nil, mac].compactMap(\.self).joined(separator: " · ")
        ItemRow(look.icon, look.tone, title: goal.name, about: .about(isDone ? nil : look.word, look.tone, isDone ? nil : standing.line(goal)), leads: true, hidesAbout: isDone) {
            VStack(alignment: .leading, spacing: 0) {
                if !meta.isEmpty { Text(meta).type(.meta).foregroundStyle(Palette.faint) }
                if isLive, goal.total > 0 {
                    HStack(spacing: Space.item) {
                        GoalThread(goal, tone: look.tone)
                        Text("\(goal.done) of \(goal.total)").type(.meta).foregroundStyle(Palette.faint).fixedSize()
                    }
                    .padding(.top, Space.related)
                }
            }
        }
        .lineLimit(isLargest ? nil : 2)
    }
}

/// Work waits for a usage limit, so nothing starts on its own.
private struct LimitBanner: View {
    @Environment(Frame.self) private var frame

    var body: some View {
        ForEach(frame.shown.filter { $0.limitReset != nil }, id: \.id) { mac in
            Notice(words(mac), tone: .idle, icon: .clock)
                .banner(on: .plain)
                .padding(.horizontal, Space.gutter).padding(.bottom, Space.related)
        }
    }

    private func words(_ mac: MacStore) -> String {
        "Usage limit reached\(frame.name(of: mac).map { " on \($0)" } ?? ""). Work starts again at \(mac.limitReset.map(mac.clock.words) ?? "")."
    }
}

extension MacStore {
    /// When the last of the usage limits that are used up resets.
    var limitReset: Date? { mac?.usage.filter { $0.pct >= 100 }.compactMap(\.resetsAt).filter { $0 > .now }.max() }
}

/// Which project a list is about, when there's more than one.
struct ProjectFilter: View {
    @Binding var project: String?
    let projects: Together<Project>
    let id: String
    @State private var isOpen = false

    var body: some View {
        let names = Set(projects.rows.map(\.item.name)).sorted()
        if names.count > 1 || project != nil {
            Button {
                Haptic.press.play()
                isOpen = true
            } label: {
                HStack(spacing: Space.related) {
                    Text(project ?? "All projects")
                    Glyph(.down, 16)
                }
            }
            .buttonStyle(.onBar)
            .padding(.horizontal, Space.gutter).padding(.vertical, Space.related)
            .accessibilityHint("Chooses a project")
            .accessibilityIdentifier(id)
            .opens($isOpen) {
                SheetFrame("Show project") {
                    choice(nil)
                    ForEach(names, id: \.self) { choice($0) }
                }
            }
            .task(id: projects.rows.count) { if projects.hasMore { await projects.more() } }
        }
    }

    private func choice(_ name: String?) -> some View {
        Choice(icon: .goals, title: name ?? "All projects", isChosen: project == name) {
            Haptic.choose.play()
            project = name
            isOpen = false
        }
    }
}

/// Nothing in what's shown, though there may be elsewhere.
struct NoneHere: View {
    let title: String
    let showAll: () -> Void
    @Environment(Frame.self) private var frame

    var body: some View {
        QuietBlock(title: title)
        Button("Show all") {
            showAll()
            frame.show(only: nil)
        }
        .buttonStyle(.small).padding(.horizontal, Space.gutter)
    }
}
