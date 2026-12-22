import SwiftUI

/// When a goal or a task starts, in the Mac's time. The Mac holds it, so Face ID is asked for once, now.
struct StartTimeSheet: View {
    enum Of { case goal, task }

    let of: Of
    let clock: MacClock
    let hours: Mac.Hours?
    /// The time it has now.
    let current: String?
    let set: (String) -> Void
    let remove: () -> Void
    @Environment(\.dismiss) private var dismiss
    @State private var isPicking = false
    @State private var picked = Date.now

    var body: some View {
        if isPicking {
            SheetFrame("Pick a time", back: { isPicking = false }) {
                TimeWheel(time: $picked, clock: clock)
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, Space.related)
                    .accessibilityIdentifier("time.wheel")
                TimelineView(.everyMinute) { moment in
                    let hasPassed = picked <= moment.date
                    VStack(spacing: Space.item) {
                        if hasPassed { Notice("That time has passed. Pick a later one.", tone: .failed, icon: .stop) }
                        Button { choose(picked) } label: {
                            HStack(spacing: Space.related) {
                                Glyph(.face, 20)
                                Text("\(of == .goal ? "Run" : "Start") at \(clock.words(picked))")
                            }
                        }
                        .buttonStyle(.main).disabled(hasPassed).accessibilityHint("Asks for Face ID")
                    }
                    .onChange(of: hasPassed) { if hasPassed { Haptic.refused.play() } }
                }
                .padding(.horizontal, Space.gutter)
            }
        } else {
            SheetFrame(current != nil ? "Change start time" : of == .goal ? "Run later" : "Start later") {
                let tonight = clock.tonight, morning = clock.morning(hours), time = current.flatMap(clock.date)
                if let tonight { usual("Tonight", tonight, time) }
                if let morning { usual(hours?.nextOpen == nil ? "Tomorrow morning" : "When work hours start", morning, time) }
                let isOwn = time != nil && time != tonight && time != morning
                Choice(icon: .clock, title: "Pick a time", about: isOwn ? time.map(clock.words) : nil, isChosen: isOwn) {
                    Haptic.press.play()
                    picked = time.map { max($0, clock.nextQuarter) } ?? clock.nextQuarter
                    isPicking = true
                }
                .accessibilityIdentifier("time.pick")
                if current != nil {
                    Palette.divider.frame(height: 1).padding(.vertical, Space.related)
                    Button {
                        dismiss()
                        remove()
                    } label: {
                        Text("Remove the start time").type(.body).foregroundStyle(Palette.text)
                            .frame(maxWidth: .infinity, minHeight: Size.button, alignment: .leading).padding(.horizontal, Space.gutter)
                    }
                    .buttonStyle(.wholeRow)
                    .accessibilityIdentifier("time.remove")
                }
            }
        }
    }

    private func usual(_ title: String, _ date: Date, _ time: Date?) -> some View {
        Choice(icon: .clock, title: title, about: clock.words(date), isChosen: time == date) { choose(date) }
    }

    private func choose(_ date: Date) {
        dismiss()
        set(clock.text(date))
    }
}

/// Apple's wheel in quarters of an hour, a week ahead. SwiftUI's own can't skip minutes.
private struct TimeWheel: UIViewRepresentable {
    @Binding var time: Date
    let clock: MacClock

    func makeUIView(context: Context) -> UIDatePicker {
        let wheel = UIDatePicker()
        wheel.datePickerMode = .dateAndTime
        wheel.preferredDatePickerStyle = .wheels
        wheel.minuteInterval = 15
        wheel.locale = Locale(identifier: "en_US")
        wheel.calendar = clock.calendar
        wheel.timeZone = clock.calendar.timeZone
        wheel.minimumDate = clock.nextQuarter.addingTimeInterval(-900)
        wheel.maximumDate = clock.nextQuarter.addingTimeInterval(7 * 86_400)
        wheel.date = time
        wheel.addTarget(context.coordinator, action: #selector(Turned.turned), for: .valueChanged)
        return wheel
    }

    func updateUIView(_ wheel: UIDatePicker, context: Context) { if wheel.date != time { wheel.date = time } }
    func makeCoordinator() -> Turned { Turned($time) }

    @MainActor final class Turned: NSObject {
        let time: Binding<Date>
        init(_ time: Binding<Date>) { self.time = time }
        @objc func turned(_ wheel: UIDatePicker) { time.wrappedValue = wheel.date }
    }
}

/// Stopping an agent loses what it was in the middle of, so it's asked first.
struct StopSheet: View {
    let title: String
    let text: String
    let button: String
    let stop: () -> Void
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        SheetFrame(title) {
            VStack(alignment: .leading, spacing: Space.group) {
                Text(text).type(.body).foregroundStyle(Palette.prose)
                Button(button) {
                    dismiss()
                    stop()
                }
                .buttonStyle(.danger)
                .accessibilityIdentifier("stop.confirm")
            }
            .padding(.horizontal, Space.gutter)
        }
    }

    init(task stop: @escaping () -> Void) {
        (title, text, button) = ("Stop this task?", "Its agent stops partway. Resume picks it up from there.", "Stop task")
        self.stop = stop
    }

    init(goal: GoalRow, _ standing: GoalStanding, clock: MacClock, stop: @escaping () -> Void) {
        (title, button) = ("Stop all work?", "Stop all work")
        text = Self.text(goal, standing, clock)
        self.stop = stop
    }

    static func text(_ goal: GoalRow, _ standing: GoalStanding, _ clock: MacClock) -> String {
        let live = goal.active
        let agents = live == 1 ? "One agent stops partway" : live == 0 ? "Its agents stop partway" : "\(live) agents stop partway"
        return switch standing.state {
        case .review: "\(agents) and the goal pauses. Continue picks them up again."
        case .scheduled: "\(agents). The goal still starts at \(goal.startAt.map(clock.words) ?? "its time")."
        case .part, .ready: "\(agents). You can resume each task from its page."
        default: "\(agents) and the goal pauses. Resume picks them up again."
        }
    }
}
