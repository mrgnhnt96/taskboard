import SwiftUI

/// What rises over an item.
@MainActor enum NeedsSheet: @MainActor Identifiable {
    case later(Matter), sendBack(Matter), other(Matter)

    var id: String {
        switch self {
        case let .later(matter): "later \(matter.id)"
        case let .sendBack(matter): "send back \(matter.id)"
        case let .other(matter): "other \(matter.id)"
        }
    }

    /// `didLeave` is told once it's off the list, with a way to undo that.
    @ViewBuilder func view(didLeave: @escaping @MainActor () -> Void = {}) -> some View {
        switch self {
        case let .later(matter): LaterSheet(matter: matter, didPutOff: didLeave)
        case let .sendBack(matter): SendBackSheet(matter: matter)
        case let .other(matter): OtherAnswerSheet(matter: matter, didClose: didLeave)
        }
    }
}

/// Puts an item off for a while, or until a goal is done.
struct LaterSheet: View {
    let matter: Matter
    var didPutOff: @MainActor () -> Void = {}
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss
    @State private var goals: Listing<GoalRow>?
    @State private var isOnGoals = false

    var body: some View {
        let others = goals?.rows.filter { $0.ref != matter.item.goalRef } ?? []
        Group {
            if isOnGoals {
                SheetFrame("After which goal", back: { isOnGoals = false }) {
                    ForEach(others) { goal in
                        Choice(icon: .goals, title: goal.name, about: goal.project) { putOff(.after(goal: goal.ref), "when \(goal.name) finishes") }
                    }
                    if goals?.hasMore == true { SkeletonRows(count: 1).onAppear { Task { await goals?.more() } }.id(others.count) }
                }
            } else {
                SheetFrame("Put off until") {
                    ForEach([1, 3], id: \.self) { hours in
                        let date = Date.now.addingTimeInterval(Double(hours) * 3600)
                        row(hours == 1 ? "1 hour" : "\(hours) hours", Lost.time(date, now: date)) { putOff(.minutes(hours * 60), Back.day(date)) }
                    }
                    let morning = matter.mac.mac?.hours.tomorrow()
                    row("Tomorrow", morning) { putOff(.tomorrow, "tomorrow" + (morning.map { " at \($0)" } ?? "")) }
                    row("Until I’m back", nil) { putOff(.back, "when you are") }
                    if !others.isEmpty {
                        Button { isOnGoals = true } label: { line("After a goal finishes") { Glyph(.go, 16) } }.buttonStyle(.wholeRow)
                    }
                }
            }
        }
        .disabled(matter.isOff)
        .onAppear { if goals == nil { goals = matter.mac.goals(.running) } }
    }

    private func row(_ title: String, _ time: String?, choose: @escaping () -> Void) -> some View {
        Button(action: choose) { line(title) { if let time { Text(time).type(.meta) } } }.buttonStyle(.wholeRow)
    }

    private func line(_ title: String, @ViewBuilder end: () -> some View) -> some View {
        HStack(spacing: Space.item) {
            Text(title).type(.body).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
            end().foregroundStyle(Palette.faint)
        }
        .padding(.horizontal, Space.gutter)
        .frame(minHeight: Size.button)
    }

    private func putOff(_ until: PutOff, _ back: String) {
        dismiss()
        Task {
            await matter.putOff(until) {
                frame.offer(Undo(text: "Put off. Back \(back).") { Task { await matter.bringBack() } })
                didPutOff()
            }
        }
    }
}

extension Mac.Hours {
    /// `8:00 AM`, when it's known when tomorrow's work hours start.
    func tomorrow(now: Date = .now, calendar: Calendar = .current) -> String? {
        guard on, let next = nextOpen.flatMap({ Hours.date($0, calendar: calendar) }) else { return nil }
        let day = calendar.date(byAdding: .day, value: 1, to: now)
        return day.map { calendar.isDate(next, inSameDayAs: $0) } == true ? Lost.time(next, now: next, calendar: calendar) : nil
    }
}

/// Sends a design back with what should change.
struct SendBackSheet: View {
    @Bindable var matter: Matter
    @Environment(\.dismiss) private var dismiss
    @State private var isMissing = false
    @FocusState private var isTyping: Bool

    var body: some View {
        SheetFrame("Send back") {
            VStack(alignment: .leading, spacing: Space.gutter) {
                WordsField(
                    label: "What should change", words: $matter.draft.note,
                    error: isMissing ? "Say what should change, so the agent has something to work from." : nil
                )
                .focused($isTyping)
                Button("Send back") {
                    guard !matter.draft.note.isBlank else { return isMissing = true }
                    dismiss()
                    Task { await matter.sendBack() }
                }
                .buttonStyle(.main)
                .disabled(matter.isOff)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.top, Space.related)
        }
        .onChange(of: matter.draft.note) { isMissing = false }
        .onAppear { isTyping = true }
    }
}

/// A to-do that isn't done: it waits on someone, needn't be, or can't be.
struct OtherAnswerSheet: View {
    @Bindable var matter: Matter
    var didClose: @MainActor () -> Void = {}
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss
    @State private var isWaiting = false
    @State private var day = 0
    @State private var isMissing = false

    var body: some View {
        if isWaiting {
            let days = AskAgain.days()
            SheetFrame("Waiting on someone", back: { isWaiting = false }) {
                VStack(alignment: .leading, spacing: Space.related) {
                    WordsField(label: "Who", words: $matter.draft.who, error: isMissing ? "Say who it waits on." : nil)
                    Text("Ask me again").type(.label).foregroundStyle(Palette.prose).padding(.top, Space.related).accessibilityAddTraits(.isHeader)
                }
                .padding(.horizontal, Space.gutter)
                .padding(.top, Space.related)
                ForEach(days.indices, id: \.self) { place in
                    Choice(icon: .clock, title: days[place].words, isChosen: day == place) {
                        Haptic.choose.play()
                        day = place
                    }
                }
                Button("Save") {
                    guard !matter.draft.who.isBlank else { return isMissing = true }
                    dismiss()
                    Task { await matter.wait(until: days[day].day) }
                }
                .buttonStyle(.main)
                .disabled(matter.isOff)
                .padding(.horizontal, Space.gutter)
                .padding(.top, Space.related)
            }
            .onChange(of: matter.draft.who) { isMissing = false }
        } else {
            SheetFrame("Another answer") {
                if matter.item.can.contains(.waiting) { Choice(icon: .wait, title: "Waiting on someone") { isWaiting = true } }
                if matter.item.can.contains(.notNeeded) {
                    Choice(icon: .no, title: "Not needed") { close(.notNeeded, "Marked not needed.") }.disabled(matter.isOff)
                }
                if matter.item.can.contains(.cantDo) {
                    Choice(icon: .stop, title: "I can’t do this") { close(.cantDo, "An agent will look for another way.") }.disabled(matter.isOff)
                }
            }
        }
    }

    private func close(_ how: ClosedTodo.How, _ words: String) {
        dismiss()
        Task {
            await matter.close(how) { [desk = frame.desk, mac = matter.mac] item in
                frame.offer(Undo(text: words) { Task { await desk.closed.undo(item, on: mac) } })
                didClose()
            }
        }
    }
}

/// The days a to-do that waits on someone can be asked about again.
enum AskAgain {
    struct Day: Equatable {
        /// `2026-12-24`
        var day: String
        var words: String
    }

    static func days(from now: Date = .now, calendar: Calendar = .current) -> [Day] {
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        return [1, 3, 7].compactMap { count in
            guard let date = calendar.date(byAdding: .day, value: count, to: now) else { return nil }
            let parts = calendar.dateComponents([.year, .month, .day], from: date)
            let day = String(format: "%04d-%02d-%02d", parts.year ?? 0, parts.month ?? 0, parts.day ?? 0)
            let words = date.formatted(style.weekday(.wide).month(.abbreviated).day())
            return Day(day: day, words: count == 1 ? "Tomorrow" : count == 7 ? "Next \(words)" : words)
        }
    }
}

extension String {
    var isBlank: Bool { trimmingCharacters(in: .whitespacesAndNewlines).isEmpty }
}
