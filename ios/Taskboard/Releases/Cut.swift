import Foundation

/// One release, however far it is: waiting for goals, building, out, or one that didn't come out.
struct Cut: Equatable, Identifiable {
    enum State: Equatable {
        case waiting([Releases.Pending.After])
        case building(since: Date?)
        case failed(Date?, why: String?)
        case out(Date?)
        /// It was cut, and the board can't see its build.
        case made(Date?)
    }

    var project: String
    var name: String
    var notes: String?
    var state: State
    /// Nil while the Mac has only set it to be cut.
    var ref: String?
    var runUrl: String?
    var pageUrl: String?
    /// The last lines its script said, out of `logLines`.
    var log: [String] = []
    var logLines = 0
    var id: String { ref ?? name }

    /// It's the one the project is busy with, or that needs another try.
    var isInProgress: Bool {
        switch state {
        case .waiting, .building, .failed: true
        case .out, .made: false
        }
    }
}

extension Cut {
    init(_ made: Releases.Made) {
        self.init(
            project: made.project, name: made.name, notes: made.notes, state: Self.state(of: made), ref: made.ref, runUrl: made.runUrl,
            pageUrl: made.pageUrl
        )
    }

    private static func state(of made: Releases.Made) -> State {
        if let failed = made.failedAt { return .failed(failed, why: made.failedReason) }
        if made.shipped == true { return .out(made.cutAt) }
        return made.shipped == false || made.runLooking == true ? .building(since: made.cutAt) : .made(made.cutAt)
    }

    init(_ release: Release) {
        let state: State = switch release.state {
        case .building: .building(since: release.cutAt)
        case .failed: .failed(release.failedAt, why: release.failedReason)
        case .out: .out(release.cutAt)
        case .unreleased, .unknown: .made(release.cutAt)
        }
        self.init(
            project: release.project, name: release.name ?? release.ref, notes: release.notes, state: state, ref: release.ref,
            runUrl: release.runUrl, pageUrl: release.pageUrl
        )
    }

    init(_ pending: Releases.Pending) {
        let isNow = pending.running == true || pending.now == true
        self.init(
            project: pending.project, name: pending.name, notes: pending.notes, state: isNow ? .building(since: pending.runningAt) : .waiting(pending.after),
            log: pending.log ?? [], logLines: pending.logLines ?? pending.log?.count ?? 0
        )
    }
}

extension Releases {
    /// What's being cut, waits, or didn't come out. A project has one at a time.
    var current: Cut? {
        if let pending { return Cut(pending) }
        if let dropped {
            return Cut(project: project ?? "", name: dropped.name, state: .failed(dropped.at, why: dropped.why))
        }
        return releases?.first.map(Cut.init).flatMap { $0.isInProgress ? $0 : nil }
    }

    var earlier: [Cut] {
        let current = current?.ref
        return (releases ?? []).map(Cut.init).filter { $0.ref != current }
    }

    /// The newest that wasn't a failure.
    var last: Cut? {
        (releases ?? []).map(Cut.init).first {
            switch $0.state {
            case .out, .made: true
            default: false
            }
        }
    }

    /// The one a page is about. One that was just set to be cut has no ref yet, and is found by its name until it does.
    func cut(ref: String?, name: String?) -> Cut? {
        if let ref { return releases?.first { $0.ref == ref }.map(Cut.init) }
        if let current, current.name == name { return current }
        return releases?.first { $0.name == name }.map(Cut.init)
    }

    /// What the next one is likely called. One that failed is likely cut again under its own name.
    var nextName: String {
        if case .failed = current?.state { return current?.name ?? "" }
        return releases?.first.flatMap { Self.next(after: $0.name) } ?? ""
    }

    /// The name with its last number one higher.
    static func next(after name: String) -> String? {
        guard let end = name.lastIndex(where: { $0.isASCII && $0.isNumber }) else { return nil }
        let start = name[...end].lastIndex { !($0.isASCII && $0.isNumber) }.map(name.index(after:)) ?? name.startIndex
        guard let number = Int(name[start...end]) else { return nil }
        let next = String(number + 1), width = name.distance(from: start, to: end) + 1
        return name[..<start] + String(repeating: "0", count: max(0, name[start] == "0" ? width - next.count : 0)) + next + name[name.index(after: end)...]
    }
}

// MARK: - How it looks

extension Cut {
    var icon: Icon {
        switch state {
        case .waiting: .clock
        case .building: .releases
        case .failed: .stop
        case .out: .tick
        case .made: .releases
        }
    }

    var tone: Tone {
        switch state {
        case .waiting, .made: .idle
        case .building: .working
        case .failed: .failed
        case .out: .done
        }
    }

    /// What it's up to: “Building, 4 min”, “Waiting for Checkout”, “Failed at 9:12 PM”.
    func word(now: Date = .now, calendar: Calendar = .current) -> String {
        switch state {
        case let .waiting(after): "Waiting for \(Self.names(after))"
        case let .building(since): since.map { "Building, \(Self.span($0, now))" } ?? "Building"
        case let .failed(at, _): Self.word("Failed", at, " ", now, calendar)
        case let .out(at): Self.word("Out", at, " since ", now, calendar)
        case let .made(at): Self.word("Cut", at, " ", now, calendar)
        }
    }

    /// The first goal it waits for by name, and how many more.
    private static func names(_ after: [Releases.Pending.After]) -> String {
        let left = after.filter { $0.state != "met" }
        guard let first = left.first else { return "the board" }
        return (first.title ?? first.ref) + (left.count > 1 ? " and \(left.count - 1) more" : "")
    }

    static func span(_ since: Date, _ now: Date) -> String {
        let minutes = Int(now.timeIntervalSince(since) / 60)
        return switch minutes {
        case ..<1: "just now"
        case ..<60: "\(minutes) min"
        default: minutes % 60 == 0 ? "\(minutes / 60) h" : "\(minutes / 60) h \(minutes % 60) min"
        }
    }

    private static func word(_ word: String, _ at: Date?, _ joint: String, _ now: Date, _ calendar: Calendar) -> String {
        guard let at else { return word }
        let isToday = calendar.isDate(at, inSameDayAs: now)
        return word + (isToday ? " at " : joint) + Hours.day(at, now: now, calendar: calendar)
    }
}

extension Hours {
    /// The time when it's today, else the day.
    static func day(_ date: Date, now: Date = .now, calendar: Calendar = .current) -> String {
        if calendar.isDate(date, inSameDayAs: now) { return Lost.time(date, now: now, calendar: calendar) }
        let days = calendar.dateComponents([.day], from: calendar.startOfDay(for: date), to: calendar.startOfDay(for: now)).day ?? 0
        if days == 1 { return "yesterday" }
        let style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone)
        if (2...6).contains(days) { return date.formatted(style.weekday(.wide)) }
        let isThisYear = calendar.isDate(date, equalTo: now, toGranularity: .year)
        return date.formatted(isThisYear ? style.month(.abbreviated).day() : style.month(.abbreviated).day().year())
    }
}

/// “3 changes”.
func changes(_ count: Int) -> String { count == 1 ? "1 change" : "\(count.formatted(.number.locale(Locale(identifier: "en_US")))) changes" }
