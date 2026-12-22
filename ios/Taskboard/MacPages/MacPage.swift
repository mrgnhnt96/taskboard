import SwiftUI

/// One Mac: how it's reached, its work hours, what's used of Claude, and what it tells this phone.
struct MacPage: View {
    let id: String
    @Environment(Frame.self) private var frame

    var body: some View {
        if let mac = frame.macs[id] { Known(mac: mac).id(ObjectIdentifier(mac)) }
    }

    private struct Known: View {
        let mac: MacStore
        @Environment(Frame.self) private var frame
        @State private var isLeaving = false

        var body: some View {
            let isDown = mac.isGone, tone: Tone = !isDown ? .plain : mac.reading.isAway ? .idle : .failed
            DetailPage(mac.name, tone: tone, refresh: { mac.tryNow() }) {
                PageHead(
                    state: isDown ? (mac.how, .off, tone) : nil, title: mac.name,
                    about: isDown ? mac.reading.heard.map { "Last updated \(Lost.time($0))" } : mac.mac?.work
                )
            } content: {
                PageSection("Connection") { Connection(mac: mac) }
                if let one = mac.mac {
                    PageSection("Work hours") { WorkHoursRow(store: mac, mac: one) }
                    if !one.usage.isEmpty {
                        PageSection("Claude usage") {
                            VStack(alignment: .leading, spacing: Space.gutter) {
                                ForEach(one.usage) { Meter(label: $0.title, percent: Int($0.pct), about: $0.reset()) }
                            }
                        }
                    }
                }
                AlertChoices(mac: mac)
                PageSection {
                    Button("Disconnect \(mac.name)") { isLeaving = true }
                        .buttonStyle(LinkWords(colour: Tone.failed.colour))
                        .padding(.horizontal, -Space.related)
                }
            }
            .sheet(isPresented: $isLeaving) { LeaveSheet(mac: mac) }
        }
    }
}

private struct Connection: View {
    let mac: MacStore
    @Environment(Frame.self) private var frame
    @Environment(\.openURL) private var openURL
    @State private var isOnReach = false

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            let isTrying = mac.state == .link(.looking)
            switch mac.reading.why {
            case .noPermission:
                FactRow(.wifi, "Same network", ["Off for Taskboard"]) {
                    Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
                }
            case .away: FactRow(.wifi, "Same network", ["You’re on another network"])
            case .notFound, .noAnswer:
                FactRow(.wifi, "Same network", ["No answer. It may be asleep or off."]) {
                    Button(isTrying ? "Trying…" : "Try again") { mac.tryNow() }.disabled(isTrying)
                }
            case nil:
                if let lost = Lost.about([mac.reading], offersTailscale: false).first {
                    FactRow(.wifi, "Same network", [lost.words]) { if case let .connectAgain(name) = lost.way { Button("Connect again") { frame.connect(again: name) } } }
                } else {
                    FactRow(.wifi, "Same network", [mac.isAwayNow ? "You’re on another network" : mac.isConnected ? "Connected" : "Looking for it"])
                }
            }
            if mac.record.addresses.away == nil {
                FactRow(.away, "Other networks", ["Not set up"]) { Button("Set up") { isOnReach = true } }
            } else {
                FactRow(.away, "Other networks", [mac.isAwayNow ? "Connected through Tailscale" : "Ready, through Tailscale"])
            }
        }
        .sheet(isPresented: $isOnReach) { ReachSheet(mac: mac) }
    }
}

private struct WorkHoursRow: View {
    let store: MacStore
    let mac: Mac
    @State private var isChoosing = false
    @State private var isSending = false
    /// What was asked and didn't happen, to ask again.
    @State private var failed: (name: String, why: String, action: Action<HoursSet>)?

    var body: some View {
        TimelineView(.everyMinute) { time in
            let hours = WorkHours(mac, now: time.date), choices = WorkHours.choices(mac, now: time.date)
            VStack(alignment: .leading, spacing: Space.related) {
                FactRow(.clock, hours.title, hours.lines) {
                    if hours.way == .stop {
                        Button("Stop now") { send("Stop now", .workToday(until: nil)) }.disabled(store.isGone || isSending)
                    }
                }
                if let failed {
                    Notice(failed.why, tone: .failed, icon: .stop) { Button(failed.name) { send(failed.name, failed.action) } }.buttonStyle(.words)
                }
                if hours.way == .extend, !choices.isEmpty {
                    Button("Work tonight") { isChoosing = true }.buttonStyle(.raised).disabled(store.isGone || isSending)
                }
            }
            .sheet(isPresented: $isChoosing) {
                SheetFrame("Work until") {
                    ForEach(choices, id: \.self) { until in
                        Choice(icon: .clock, title: until == "23:59" ? "Midnight" : WorkHours.clock(until)) {
                            isChoosing = false
                            send("Work tonight", .workToday(until: until))
                        }
                    }
                }
            }
        }
    }

    private func send(_ name: String, _ action: Action<HoursSet>) {
        guard !isSending else { return }
        isSending = true
        failed = nil
        Task {
            defer { isSending = false }
            do throws(MacError) {
                _ = try await store.perform(action)
                Haptic.sent.play()
                await store.look()
            } catch {
                guard let why = error.words(on: store.name) else { return }
                failed = (name, "Its hours didn’t change. \(why)", action)
                Haptic.refused.play()
            }
        }
    }
}

private struct AlertChoices: View {
    let mac: MacStore
    @Environment(Notifications.self) private var notifications: Notifications?
    @Environment(\.openURL) private var openURL
    @State private var choices: AlertsOf

    init(mac: MacStore) {
        self.mac = mac
        _choices = State(wrappedValue: AlertsOf(mac))
    }

    var body: some View {
        // Never read, they aren't known to be on or off.
        if choices.isKnown { PageSection("Alerts") { all } } else if !mac.isGone { PageSection("Alerts") { SkeletonRows(count: 3).padding(.horizontal, -Space.gutter) } }
    }

    private var all: some View {
        VStack(alignment: .leading, spacing: 0) {
            switch notifications?.permission {
            case .refused:
                Notice("Notifications are off for Taskboard.", tone: .failed, icon: .phone) {
                    Button("Open Settings") { openURL(URL(string: UIApplication.openNotificationSettingsURLString)!) }
                }
                .buttonStyle(.words)
            case .unasked:
                Notice("Notifications aren’t on yet.", tone: .idle, icon: .phone) { Button("Turn on") { Task { await notifications?.turnOn() } } }.buttonStyle(.words)
            default:
                if let why = choices.trouble { Notice(why, tone: .idle, icon: .phone) }
            }
            if let failed = choices.failed {
                Notice(failed.why, tone: .failed, icon: .stop) { Button("Try again") { Task { await choices.set(failed.kind, failed.isOn) } } }
                    .buttonStyle(.words)
            }
            ForEach(AlertKind.allCases, id: \.self) { kind in
                Toggle(isOn: Binding { choices[kind] ?? false } set: { isOn in
                    Haptic.choose.play()
                    Task { await choices.set(kind, isOn) }
                }) {
                    HStack(spacing: Space.item) {
                        Glyph(kind.icon).foregroundStyle(Palette.faint)
                        Text(kind.title).type(.body).foregroundStyle(Palette.text)
                    }
                }
                .toggleStyle(.board)
                .frame(minHeight: Size.button)
                .disabled(mac.isGone)
            }
        }
    }
}

private struct LeaveSheet: View {
    let mac: MacStore
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss
    @State private var isSending = false

    var body: some View {
        SheetFrame("Disconnect \(mac.name)?") {
            VStack(alignment: .leading, spacing: Space.gutter) {
                Text("Its work leaves this iPhone and its alerts stop. To connect again, scan the code on the Mac.")
                    .type(.body).foregroundStyle(Palette.prose)
                if mac.isGone {
                    // It never hears of this, and goes on sending.
                    Notice("Can’t tell \(mac.name) now. Remove this iPhone on the Mac too.", tone: .idle)
                }
                Button("Disconnect") { leave() }.buttonStyle(.danger).disabled(isSending)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.related)
        }
    }

    private func leave() {
        isSending = true
        Task {
            await frame.disconnect(mac)
            Haptic.sent.play()
            dismiss()
        }
    }
}

extension Frame {
    /// Forgets a Mac, and tells it when it can be reached. Its page closes.
    func disconnect(_ mac: MacStore) async {
        if !mac.isGone { _ = try? await mac.perform(.leave) }
        pop()
        macs.forget(mac.id)
    }
}
