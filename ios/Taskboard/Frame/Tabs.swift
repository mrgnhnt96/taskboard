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
        case .todo: "To-do"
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
        case .stage, .plan: .goal
        default: .needs
        }
    }
}

enum Hours {
    /// The Mac's `2026-12-21T08:00`.
    static func date(_ text: String, calendar: Calendar = .current) -> Date? {
        let format = Date.ISO8601FormatStyle(timeZone: calendar.timeZone).year().month().day()
            .dateTimeSeparator(.standard).time(includingFractionalSeconds: false)
        return try? format.parse(text.count == 16 ? text + ":00" : text)
    }

    /// `at 8:00 AM` out of the Mac's `2026-12-21T08:00`, with the day when it's further off than tomorrow.
    static func next(_ text: String, now: Date = .now, calendar: Calendar = .current) -> String? {
        guard let date = date(text, calendar: calendar) else { return nil }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        return (days > 1 ? "\(date.formatted(style.weekday(.wide))) " : "") + "at " + Lost.time(date, now: date, calendar: calendar)
    }
}

extension Frame {
    /// Which Mac a row is on, when there's more than one it could be.
    func name(of mac: MacStore) -> String? { shown.count > 1 ? mac.name : nil }
}

extension View {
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
