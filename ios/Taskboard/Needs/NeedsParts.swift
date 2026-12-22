import SwiftUI

extension NeedsItem.Kind {
    /// The heading it's under in the list, in the list's order.
    enum Group: String, CaseIterable {
        case agents = "Agents waiting", stopped = "Stopped", decide = "Decide", todos = "Your to-dos"
    }

    var group: Group {
        switch self {
        case .question, .alert, .unknown: .agents
        case .failed, .lost, .stage: .stopped
        case .design, .plan: .decide
        case .todo: .todos
        }
    }

    /// The list's one button for it, when it isn't answered there.
    var opening: String {
        switch self {
        case .question: "Answer"
        case .design: "See the design"
        case .todo: "See the steps"
        case .stage: "See what’s finished"
        case .failed: "See what failed"
        case .lost: "See where it stopped"
        case .plan: "See the plan"
        case .alert, .unknown: "See what it is"
        }
    }
}

extension NeedsItem {
    /// How long it has waited: `2h`.
    func age(_ now: Date = .now) -> String {
        let minutes = max(0, Int(now.timeIntervalSince(at) / 60))
        return minutes < 1 ? "now" : minutes < 60 ? "\(minutes)m" : minutes < 1440 ? "\(minutes / 60)h" : "\(minutes / 1440)d"
    }

    /// Whose thread it's on.
    var goalRef: String? { goal?.ref ?? (kind == .stage || kind == .plan ? ref : nil) }
}

extension Matter {
    var tone: Tone { outcome?.tone ?? item.kind.tone }
    var icon: Icon { outcome == nil ? item.kind.icon : .tick }
    /// `Question 2h`, or how it ended.
    var state: String { outcome?.words ?? "\(item.kind.name) \(item.age())" }
}

/// Reads as a line: its icon, then its kind and age or how it ended.
struct StateLine: View {
    let matter: Matter

    var body: some View {
        HStack(spacing: Space.related) {
            Glyph(matter.icon, 20)
            Text(matter.state).type(.metaStrong)
        }
        .foregroundStyle(matter.tone.onTint)
        .accessibilityElement(children: .combine)
    }
}

/// What can't go on until it's settled. It's there only when something can't.
struct HoldsLine: View {
    let item: NeedsItem

    var body: some View {
        if let count = item.holds, count > 0 { Text("Holds \(count) \(count == 1 ? "task" : "tasks")").type(.meta).foregroundStyle(Palette.text) }
    }
}

/// The tint behind what a page is about, out to the edges and up behind what's above.
struct Tinted: ViewModifier {
    let tone: Tone
    func body(content: Content) -> some View {
        content.frame(maxWidth: .infinity, alignment: .leading).background { tone.tint.padding(.horizontal, -200) }
    }
}

/// The goal's thread along the bottom of the tint, with this one's own segment as it ended.
struct MatterThread: View {
    let matter: Matter
    @State private var goal: Page<Goal>?
    @State private var ended: [GoalThread.Segment]?

    var body: some View {
        if let ref = matter.item.goalRef {
            Group {
                if let row = goal?.value?.row, row.total > 0 {
                    GoalThread(segments: ended ?? GoalThread.segments(of: row), tone: matter.item.kind.tone)
                } else {
                    Color.clear.frame(height: 14)
                }
            }
            .onAppear { if goal == nil { goal = matter.mac.goal(ref) } }
            .onChange(of: matter.outcome, initial: true) { _, outcome in
                // The goal's counts change too, and then its segments are other tasks'.
                guard let outcome else { return ended = nil }
                guard ended == nil, let row = goal?.value?.row else { return }
                var segments = GoalThread.segments(of: row)
                if let place = segments.firstIndex(of: .current) { segments[place] = outcome.segment }
                ended = segments
            }
        }
    }
}

/// What didn't happen, with the same thing to try again.
struct DeedNotice: View {
    let deed: Deed
    var isOff = false

    var body: some View {
        if let failure = deed.failure {
            Notice(failure.words, tone: .failed) {
                Button(failure.act.again) { Task { await deed.again() } }.disabled(isOff)
            }
            .buttonStyle(.words)
            .transition(.opacity)
        }
    }
}

/// Answers now, or when the Mac's work hours start.
struct SendButtons: View {
    let matter: Matter
    @Environment(Frame.self) private var frame

    var body: some View {
        ButtonRow {
            if let morning = matter.morning {
                Button("Send \(morning)") { Task { await schedule() } }.buttonStyle(.quiet)
                    .accessibilityLabel("Send \(morning), when work hours start")
            }
            Button("Send now") { Task { await matter.send() } }.buttonStyle(.main)
        }
        .disabled(matter.isOff)
    }

    private func schedule() async {
        await matter.send(.morning)
        guard matter.canTakeBack, let outcome = matter.outcome else { return }
        frame.offer(Undo(text: outcome.words) { Task { await matter.change() } })
    }
}

/// Room for the owner's own words, growing as they're typed.
struct WordsField: View {
    let label: String
    @Binding var words: String
    var error: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.inside) {
            Text(label).type(.label).foregroundStyle(Palette.prose).accessibilityHidden(true)
            TextField("", text: $words, axis: .vertical)
                .type(.body)
                .foregroundStyle(Palette.text)
                .lineLimit(1...8)
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.item)
                .frame(minHeight: Size.button)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.control))
                .overlay {
                    RoundedRectangle(cornerRadius: Radius.control).strokeBorder(error == nil ? Palette.outline : Tone.failed.colour, lineWidth: error == nil ? 1 : 2)
                }
                .accessibilityLabel(label)
            if let error { Text(error).type(.meta).foregroundStyle(Tone.failed.colour) }
        }
    }
}

/// When something that was put off comes back.
enum Back {
    /// `tomorrow at 8:00 AM`
    static func day(_ date: Date, now: Date = .now, calendar: Calendar = .current) -> String {
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        let day = days <= 0 ? "" : days == 1 ? "tomorrow " : "\(date.formatted(style.weekday(.wide).month(.abbreviated).day())) "
        return day + "at " + Lost.time(date, now: date, calendar: calendar)
    }

    static func line(_ later: NeedsItem.Later, goal: String?) -> String {
        if let ref = later.afterGoal { return "Back when \(goal ?? ref) finishes" }
        if later.back == true { return "Back when you are" }
        return later.date.map { "Back \(day($0))" } ?? "Back later"
    }
}

extension NeedsItem.Later {
    var date: Date? { until.flatMap { try? Date($0, strategy: .iso8601) } }

    /// Puts it off to the same time again.
    var again: PutOff {
        if let afterGoal { return .after(goal: afterGoal) }
        if back == true { return .back }
        guard let date else { return .tomorrow }
        return .minutes(max(1, Int((date.timeIntervalSinceNow / 60).rounded(.up))))
    }
}

/// What's open on top of the list.
enum NeedsPlace: Hashable {
    /// One item, by its Mac's id and its own key. It needn't be in the list.
    case item(mac: String, key: String)
    case handled
}

extension Matter {
    var place: NeedsPlace { .item(mac: mac.id, key: item.key) }
}
