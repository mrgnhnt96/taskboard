import Foundation

/// The Mac's own time, which start times are in: `2026-12-22T23:00`.
struct MacClock: Equatable {
    var calendar: Calendar
    var now: Date

    init(zone: String?, now: Date = .now) {
        calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = zone.flatMap(TimeZone.init(identifier:)) ?? .current
        self.now = now
    }

    private var format: Date.ISO8601FormatStyle {
        Date.ISO8601FormatStyle(timeZone: calendar.timeZone).year().month().day().dateTimeSeparator(.standard).time(includingFractionalSeconds: false)
    }

    func date(_ text: String) -> Date? { try? format.parse(text.count == 16 ? text + ":00" : text) }
    func text(_ date: Date) -> String { String(date.formatted(format).prefix(16)) }

    /// `9:45 PM`, `9:45 PM tomorrow` or `9:45 PM on Thursday`.
    func words(_ date: Date) -> String {
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: now), to: calendar.startOfDay(for: date)).day ?? 0
        let time = Lost.time(date, now: date, calendar: calendar)
        if days == 0 { return time }
        if days == 1 { return "\(time) tomorrow" }
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        return "\(time) on \(date.formatted(days < 7 ? style.weekday(.wide) : style.month(.abbreviated).day()))"
    }

    func words(_ text: String) -> String { date(text).map(words) ?? text }

    // MARK: - Usual start times

    /// 11:00 PM today, until it has passed.
    var tonight: Date? { calendar.date(bySettingHour: 23, minute: 0, second: 0, of: now).flatMap { $0 > now ? $0 : nil } }

    /// When work hours open next. Tomorrow at 8:00 AM where they aren't kept.
    func morning(_ hours: Mac.Hours?) -> Date? {
        if let next = hours?.nextOpen.flatMap(date), next > now { return next }
        return calendar.date(byAdding: .day, value: 1, to: now).flatMap { calendar.date(bySettingHour: 8, minute: 0, second: 0, of: $0) }
    }

    /// The next quarter of an hour.
    var nextQuarter: Date { Date(timeIntervalSince1970: (now.timeIntervalSince1970 / 900).rounded(.down) * 900 + 900) }
}

extension MacStore {
    var clock: MacClock { MacClock(zone: mac?.tz) }
}

enum Ago {
    /// `24m`, `3h` or `2d`.
    static func length(_ from: Date, _ now: Date) -> String {
        let minutes = max(0, Int(now.timeIntervalSince(from) / 60))
        return minutes < 60 ? "\(max(1, minutes))m" : minutes < 1440 ? "\(minutes / 60)h" : "\(minutes / 1440)d"
    }

    static func words(_ date: Date, _ now: Date) -> String { now.timeIntervalSince(date) < 60 ? "Just now" : "\(length(date, now)) ago" }
}
