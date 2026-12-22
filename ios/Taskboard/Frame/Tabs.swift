import SwiftUI

struct Appearance: Equatable {
    var word: String?
    var icon: Icon
    var tone: Tone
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
