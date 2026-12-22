import Foundation

/// Macs the app can't talk to now, as the screen says it above what it last read from them.
struct Lost: Equatable, Identifiable {
    enum Way: Equatable {
        case tryAgain([String])
        case settings
        /// Offered once. After that it's Try again.
        case tailscale
        /// The Mac's name.
        case connectAgain(String)
        /// Only an update helps.
        case none
    }

    /// What's known of one Mac's connection.
    struct Reading {
        var id: String
        var name: String
        var state: MacStore.State
        /// Why it was last lost, while it's tried again.
        var reason: Unreachable?
        var heard: Date?
    }

    var words: String
    var tone: Tone
    var way: Way
    /// It's being tried right now.
    var isTrying = false
    var id: String { words }

    /// One line for all that can't be reached, then one for each Mac that something else is wrong with. `macs` are the
    /// ones the screen shows.
    static func about(_ macs: [Reading], offersTailscale: Bool, now: Date = .now) -> [Lost] {
        let gone = macs.filter { $0.why != nil }
        return [gone.isEmpty ? nil : unreachable(gone, of: macs, offersTailscale, now)].compactMap(\.self) + macs.compactMap(other)
    }

    private static func unreachable(_ gone: [Reading], of macs: [Reading], _ offersTailscale: Bool, _ now: Date) -> Lost {
        let all = gone.count == macs.count, only = gone.count == 1 ? gone[0].name : nil
        let heard = gone.compactMap(\.heard).min().map { " Last updated \(time($0, now: now))." } ?? ""
        let isTrying = gone.allSatisfy { $0.state == .link(.looking) }
        let again = Way.tryAgain(gone.map(\.id))
        if gone.contains(where: { $0.why == .noPermission }) {
            return Lost(words: "Local Network is off for Taskboard, so it can’t find \(only ?? "your Macs").\(heard)", tone: .failed, way: .settings)
        }
        if all, gone.allSatisfy({ $0.why == .away }) {
            let network = only.map { "\($0)’s network" } ?? "your Macs’ network"
            return Lost(
                words: "You’re away from \(network), so nothing can be sent.\(heard)", tone: .idle, way: offersTailscale ? .tailscale : again,
                isTrying: isTrying
            )
        }
        if all {
            let whom = only ?? (gone.count == 2 ? "both Macs" : "all your Macs")
            return Lost(words: "Lost connection to \(whom).\(heard)", tone: .failed, way: again, isTrying: isTrying)
        }
        let names = gone.map(\.name).formatted(.list(type: .or).locale(Locale(identifier: "en_US")))
        return Lost(words: "Can’t reach \(names).\(heard)", tone: .idle, way: again, isTrying: isTrying)
    }

    private static func other(_ mac: Reading) -> Lost? {
        switch mac.state {
        case .pairAgain, .link(.unpaired): Lost(words: "\(mac.name) no longer knows this iPhone.", tone: .failed, way: .connectAgain(mac.name))
        case let .link(.oldApp(text)): Lost(words: text, tone: .failed, way: .none)
        case let .link(.oldMac(text)): Lost(words: text, tone: .failed, way: .tryAgain([mac.id]))
        default: nil
        }
    }

    /// The time alone when it was today.
    static func time(_ date: Date, now: Date = .now, calendar: Calendar = .current) -> String {
        var style = Date.FormatStyle(locale: Locale(identifier: "en_US"), calendar: calendar, timeZone: calendar.timeZone).hour().minute()
        if !calendar.isDate(date, inSameDayAs: now) { style = style.month(.abbreviated).day() }
        // iOS puts a narrow space before AM and PM, and "at" after a date.
        return date.formatted(style).replacing("\u{202f}", with: " ").replacing(" at ", with: ", ")
    }

    /// Why one thing's buttons are off, on its own page.
    static func item(on mac: Reading) -> String? {
        switch mac.why {
        case .away: "You’re away from \(mac.name)’s network, so this can’t be sent."
        case .noPermission: "Local Network is off for Taskboard, so it can’t find \(mac.name)."
        case .notFound, .noAnswer: "Can’t reach \(mac.name)."
        case nil: other(mac)?.words
        }
    }
}

extension Lost.Reading {
    var isAway: Bool { why == .away }

    /// Why it can't be reached, also while it's tried again.
    var why: Unreachable? {
        switch state {
        case let .link(.unreachable(why)): why
        case .link(.looking): reason
        default: nil
        }
    }
}

extension MacStore {
    var reading: Lost.Reading { .init(id: id, name: name, state: state, reason: lastReason, heard: record.heard) }
    /// Nothing can be sent to it now, and it isn't just being found.
    var isGone: Bool { Lost.item(on: reading) != nil }
}
