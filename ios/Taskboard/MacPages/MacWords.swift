import Foundation

enum MacRoute: Hashable {
    case all
    case one(String)
}

extension MacStore {
    /// It answers, but through Tailscale.
    var isAwayNow: Bool { state == .link(.connected(.away)) }

    /// How it's reached, in one line.
    var how: String {
        switch reading.why {
        case .away: return "You’re away from its network"
        case .noPermission: return "Local Network is off"
        case .notFound, .noAnswer: return "Can’t reach it"
        case nil: break
        }
        if let lost = Lost.item(on: reading) { return lost }
        guard case let .link(.connected(way)) = state else { return "Looking for it" }
        return way == .away ? "Connected through Tailscale" : "Connected on this network"
    }
}

extension Mac {
    /// “4 agents working on 3 goals”.
    var work: String {
        guard running.tasks > 0 else { return "No agents working" }
        let agents = running.tasks == 1 ? "1 agent working" : "\(running.tasks) agents working"
        return running.goals == 0 ? agents : agents + " on " + (running.goals == 1 ? "1 goal" : "\(running.goals) goals")
    }

    /// Said where there's no meter, once little is left.
    var hotUsage: String? {
        guard let short = usage.first(where: { $0.key == "five_hour" }), short.pct >= 80 else { return nil }
        return "\(Int(short.pct))% of Claude’s 5-hour limit used"
    }

    /// Its own days and times. The phone may be in another time zone.
    var calendar: Calendar {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = TimeZone(identifier: tz) ?? .current
        return calendar
    }
}

extension Mac.Usage {
    var title: String {
        switch key {
        case "five_hour": "5 hours"
        case "seven_day": "Week"
        default: label
        }
    }

    /// “Resets at 11:20 PM”, “Resets Friday at 9:00 AM”.
    func reset(now: Date = .now, calendar: Calendar = .current) -> String? {
        guard let resetsAt, resetsAt > now else { return nil }
        let time = Lost.time(resetsAt, now: resetsAt, calendar: calendar)
        guard !calendar.isDate(resetsAt, inSameDayAs: now) else { return "Resets at \(time)" }
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        return "Resets \(resetsAt.formatted(style.weekday(.wide))) at \(time)"
    }
}

/// A Mac's work hours, as its page says them.
struct WorkHours: Equatable {
    enum Way: Equatable {
        /// It can work later than its hours today.
        case extend
        case stop
        case none
    }

    var title: String
    var lines: [String]
    var way: Way
}

extension WorkHours {
    init(_ mac: Mac, now: Date = .now) {
        let hours = mac.hours
        guard hours.on else {
            self.init(title: "Always open", lines: [], way: .none)
            return
        }
        var lines = hours.span.map { [$0] } ?? []
        if let until = hours.todayUntil {
            self.init(title: "Working until \(Self.clock(until))", lines: lines, way: .stop)
        } else if hours.open {
            self.init(title: "Open now", lines: lines, way: .extend)
        } else {
            let next = hours.nextOpen.flatMap { Hours.next($0, now: now, calendar: mac.calendar) }
            let title = next.map { "Closed until \($0.hasPrefix("at ") ? String($0.dropFirst(3)) : $0)" } ?? "Closed"
            if mac.running.goals > 0 { lines.insert(mac.running.goals == 1 ? "1 goal is finishing" : "\(mac.running.goals) goals are finishing", at: 0) }
            self.init(title: title, lines: lines, way: .extend)
        }
    }

    /// “10:30 PM” out of `22:30`.
    static func clock(_ text: String) -> String {
        let parts = text.split(separator: ":").compactMap { Int($0) }
        guard parts.count == 2 else { return text }
        if parts == [23, 59] { return "midnight" }
        return "\((parts[0] + 11) % 12 + 1):\(parts[1] < 10 ? "0" : "")\(parts[1]) \(parts[0] < 12 ? "AM" : "PM")"
    }

    /// Those still ahead on the Mac's clock. One that has passed would mean tomorrow's.
    static func choices(_ mac: Mac, now: Date = .now) -> [String] {
        let time = mac.calendar.dateComponents([.hour, .minute], from: now), minute = (time.hour ?? 0) * 60 + (time.minute ?? 0)
        return [(22 * 60 + 30, "22:30"), (23 * 60 + 30, "23:30"), (24 * 60 - 1, "23:59")].filter { $0.0 > minute }.map(\.1)
    }
}

extension AlertKind {
    var title: String {
        switch self {
        case .question: "A question"
        case .approve: "Something to approve or do"
        case .broken: "Something broke"
        case .idle: "Nothing is running"
        case .finished: "A goal finished"
        }
    }

    var icon: Icon {
        switch self {
        case .question: .question
        case .approve: .design
        case .broken: .stop
        case .idle: .clock
        case .finished: .goals
        }
    }
}

extension Alerts {
    subscript(_ kind: AlertKind) -> Bool {
        switch kind {
        case .question: question
        case .approve: approve
        case .broken: broken
        case .idle: idle
        case .finished: finished
        }
    }
}
