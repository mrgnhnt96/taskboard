import SwiftUI

/// The rows of a tab from every shown Mac, or why there are none.
private struct Rows<Item: Row, One: View>: View {
    let together: Together<Item>
    let empty: String
    var emptyText: String?
    @ViewBuilder let row: (Together<Item>.Placed) -> One

    var body: some View {
        let rows = together.rows
        if !rows.isEmpty {
            ForEach(rows) { row($0) }
            if together.hasMore { SkeletonRows(count: 2).onAppear { Task { await together.more() } }.id(rows.count) }
        } else if together.isLoading {
            SkeletonRows()
        } else {
            // A Mac that was never read may have anything.
            QuietBlock(title: together.isUnknown ? "Nothing read yet" : empty, text: together.isUnknown ? nil : emptyText)
        }
    }
}

struct NeedsTab: View {
    @Environment(Frame.self) private var frame
    @State private var items = Together<NeedsItem>({ $0.needs() }) { $0.at < $1.at }

    var body: some View {
        TabPage(.needs, tone: items.rows.isEmpty ? .plain : .needs, refresh: items.refresh) {
            Rows(together: items, empty: "No agents are waiting on you", emptyText: working) { one in
                let kind = one.item.kind
                ItemRow(kind.icon, kind.tone, title: one.item.title, about: .about(kind.name, kind.tone, one.item.project, frame.name(of: one.mac)))
            }
        }
        .following(items)
    }

    private var working: String? {
        let macs = frame.shown.compactMap(\.mac), count = macs.reduce(0) { $0 + $1.running.tasks }
        let hours = macs.first { $0.hours.on && !$0.hours.open }?.hours.nextOpen.flatMap { Hours.next($0) }.map { " Work hours start again \($0)." } ?? ""
        return macs.isEmpty ? nil : (count == 0 ? "None are working." : count == 1 ? "1 is working." : "\(count) are working.") + hours
    }
}

struct GoalsTab: View {
    @Environment(Frame.self) private var frame
    @State private var running = Together<GoalRow>({ $0.goals(.running) }) { $0.updatedAt > $1.updatedAt }

    var body: some View {
        TabPage(.goals, refresh: running.refresh) {
            Rows(together: running, empty: "No goals are running") { one in
                let state = one.item.look
                ItemRow(state.icon, state.tone, title: one.item.name, about: .about(state.word, state.tone, one.item.project, frame.name(of: one.mac))) {
                    if one.item.total > 0 { GoalThread(one.item, tone: state.tone) }
                }
                .accessibilityValue("\(one.item.done) of \(one.item.total) tasks done")
            }
        }
        .following(running)
    }
}

struct IdeasTab: View {
    @Environment(Frame.self) private var frame
    @State private var ideas = Together<IdeaRow>({ $0.ideas() }) { $0.updatedAt > $1.updatedAt }

    var body: some View {
        TabPage(.ideas, refresh: ideas.refresh) {
            Rows(together: ideas, empty: "No ideas yet") { one in
                let state = one.item.look
                ItemRow(.ideas, state.tone, title: one.item.title, about: .about(state.word, state.tone, one.item.project, frame.name(of: one.mac)))
            }
        }
        .following(ideas)
    }
}

struct ReleasesTab: View {
    @Environment(Frame.self) private var frame
    @State private var projects = Together<Project>({ $0.projects() }) { $0.name < $1.name }

    var body: some View {
        let some = projects.rows.filter(\.item.releases)
        TabPage(.releases, refresh: projects.refresh) {
            if !some.isEmpty {
                ForEach(some) { ProjectReleases(project: $0.item.name, mac: $0.mac) }
            } else if projects.isLoading || projects.hasMore {
                SkeletonRows().task(id: projects.rows.count) { await projects.more() }
            } else {
                QuietBlock(title: projects.isUnknown ? "Nothing read yet" : "No releases yet")
            }
        }
        .following(projects)
    }
}

/// Where a project's releases are.
private struct ProjectReleases: View {
    let project: String
    let mac: MacStore
    @Environment(Frame.self) private var frame
    @State private var page: Page<Releases>?

    var body: some View {
        let last = page?.value?.releases?.first { $0.failedAt == nil && $0.cutAt != nil }, waiting = page?.value?.unreleased ?? 0
        ItemRow(.releases, waiting > 0 ? .idle : .done, title: project, about: .about(nil, .plain, Self.words(waiting, last), frame.name(of: mac)))
            .onAppear { if page == nil { page = mac.releases(project: project) } }
    }

    static func words(_ waiting: Int, _ last: Releases.Made?) -> String? {
        let name = last?.name
        if waiting > 0 { return "\(waiting) \(waiting == 1 ? "change" : "changes")" + (name.map { " since \($0)" } ?? "") }
        guard let name, let cut = last?.cutAt else { return nil }
        return "\(name) out \(cut.formatted(.dateTime.month(.abbreviated).day().locale(Locale(identifier: "en_US"))))"
    }
}

// MARK: - How things look

struct Appearance: Equatable {
    var word: String?
    var icon: Icon
    var tone: Tone
}

extension GoalRow {
    /// The first of these that's so.
    var look: Appearance {
        if failed > 0 { return Appearance(word: "Failed", icon: .stop, tone: .failed) }
        if needs > 0 { return Appearance(word: "Needs you", icon: .question, tone: .needs) }
        if state == .finished { return Appearance(word: "Done", icon: .tick, tone: .done) }
        if paused { return Appearance(word: "Paused", icon: .goals, tone: .idle) }
        if state == .running { return Appearance(word: "Running", icon: .goals, tone: .working) }
        return Appearance(word: "Ready", icon: .goals, tone: .idle)
    }
}

extension IdeaRow {
    var look: Appearance {
        switch state {
        case .digging: Appearance(word: "Looking into it", icon: .ideas, tone: .working)
        case .reported: Appearance(word: "Report ready", icon: .ideas, tone: .goal)
        case .planned: Appearance(word: "Planned", icon: .ideas, tone: .done)
        case .shelved: Appearance(word: "Shelved", icon: .ideas, tone: .idle)
        case .dropped: Appearance(word: "Dropped", icon: .ideas, tone: .idle)
        case .new, .unknown: Appearance(word: nil, icon: .ideas, tone: .idle)
        }
    }
}

extension NeedsItem.Kind {
    var name: String {
        switch self {
        case .question: "Question"
        case .design: "Design ready"
        case .todo: "For you to do"
        case .stage: "Review stop"
        case .failed: "Failed"
        case .lost: "Terminal closed"
        case .plan: "Plan ready"
        case .alert, .unknown: "Needs you"
        }
    }

    var icon: Icon {
        switch self {
        case .question: .question
        case .design: .design
        case .todo: .todo
        case .stage: .flag
        case .failed: .stop
        case .lost: .closed
        case .plan: .goals
        case .alert, .unknown: .needs
        }
    }

    var tone: Tone {
        switch self {
        case .failed, .lost: .failed
        case .design, .plan: .goal
        default: .needs
        }
    }
}

enum Hours {
    /// `at 8:00 AM` out of the Mac's `2026-12-21T08:00`, with the day when it's further off than tomorrow.
    static func next(_ text: String, now: Date = .now, calendar: Calendar = .current) -> String? {
        let zone = calendar.timeZone, format = Date.ISO8601FormatStyle(timeZone: zone).year().month().day()
            .dateTimeSeparator(.standard).time(includingFractionalSeconds: false)
        guard let date = try? format.parse(text.count == 16 ? text + ":00" : text) else { return nil }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: zone)
        return (days > 1 ? "\(date.formatted(style.weekday(.wide))) " : "") + "at " + Lost.time(date, now: date, calendar: calendar)
    }
}

extension Frame {
    /// Which Mac a row is on, when there's more than one it could be.
    func name(of mac: MacStore) -> String? { shown.count > 1 ? mac.name : nil }
}

private extension View {
    /// Keeps a tab's list to the Macs that are shown.
    func following<Item: Row>(_ together: Together<Item>) -> some View { modifier(Following(together: together)) }
}

private struct Following<Item: Row>: ViewModifier {
    let together: Together<Item>
    @Environment(Frame.self) private var frame

    func body(content: Content) -> some View {
        // One that was connected again is another store under the same id.
        content.onChange(of: frame.shown.map(ObjectIdentifier.init), initial: true) { together.follow(frame.shown) }
    }
}
