import SwiftUI

/// One release, followed from waiting to out.
struct ReleasePage: View {
    let route: ReleaseRoute
    @Environment(Frame.self) private var frame

    var body: some View {
        if let mac = frame.macs[route.mac] { Followed(route: route, mac: mac).id(ObjectIdentifier(mac)) }
    }

    private struct Followed: View {
        let route: ReleaseRoute
        let mac: MacStore
        @Environment(Frame.self) private var frame
        @Environment(\.openURL) private var openURL
        @State private var pages: Pages
        @State private var contents: ReleaseContents?
        @State private var isWholeLog = false
        @State private var isSending = false
        @State private var failure: String?

        init(route: ReleaseRoute, mac: MacStore) {
            self.route = route
            self.mac = mac
            _pages = State(wrappedValue: Pages(route, on: mac))
        }

        var body: some View {
            let cut = pages.cut, title = cut?.name ?? route.name ?? "Release"
            DetailPage(title, tone: cut?.tone ?? .plain, refresh: pages.refresh) {
                TimelineView(.everyMinute) { time in
                    VStack(alignment: .leading, spacing: 0) {
                        PageHead(
                            state: cut.map { ($0.word(now: time.date), $0.icon, $0.tone) }, title: title,
                            about: .joined(cut?.project ?? route.project, frame.name(of: mac))
                        )
                        if let cut { progress(cut) }
                    }
                }
            } content: {
                if let cut { sections(cut) } else if pages.isGone { QuietBlock(title: "It isn’t being cut any more") } else if !mac.isGone { SkeletonRows(count: 3) }
            } foot: {
                if let cut, hasFoot(cut) { foot(cut) }
            }
            .task { await pages.settle() }
            .onChange(of: cut.map { [$0.ref ?? "unreleased", $0.project] }, initial: true) { _, now in
                contents = now.map { ReleaseContents($0[0], project: $0[1], on: mac) }
            }
        }

        // MARK: - What's known

        @ViewBuilder private func progress(_ cut: Cut) -> some View {
            switch cut.state {
            case let .waiting(after):
                let goals = after.filter { $0.total != nil }, done = goals.reduce(0) { $0 + ($1.done ?? 0) }, total = goals.reduce(0) { $0 + ($1.total ?? 0) }
                if total > 0 {
                    GoalThread(segments: (0..<total).map { $0 < done ? .done : .waiting }, tone: cut.tone).accessibilityHidden(true)
                    Text("\(done) of \(total) tasks").type(.meta).foregroundStyle(Palette.faint)
                        .padding(.horizontal, Space.gutter)
                        .padding(.vertical, Space.related)
                }
            case .building: GoalThread(segments: [.running], tone: cut.tone).accessibilityHidden(true)
            default: EmptyView()
            }
        }

        @ViewBuilder private func sections(_ cut: Cut) -> some View {
            if case let .failed(_, why?) = cut.state {
                PageSection("Why it failed") { Text(why).type(.body).foregroundStyle(Palette.prose).textSelection(.enabled) }
            }
            if !cut.log.isEmpty {
                PageSection("Build output") {
                    LogLines(lines: isWholeLog ? cut.log : cut.log.suffix(4))
                    if !isWholeLog, cut.log.count > 4 {
                        Button("Show the last \(cut.log.count) lines") { isWholeLog = true }.buttonStyle(.words).padding(.horizontal, -Space.related)
                    }
                }
            }
            if let notes = cut.notes, !notes.isEmpty {
                PageSection("Notes") { Text(notes).type(.body).foregroundStyle(Palette.prose).textSelection(.enabled) }
            }
            if let contents, contents.list.total > 0 {
                GroupHeading(title: changes(contents.list.total))
                WorkList(contents: contents)
            }
        }

        // MARK: - What can be done

        private func hasFoot(_ cut: Cut) -> Bool {
            switch cut.state {
            case .waiting, .failed: true
            case .building: cut.runUrl != nil
            case .out, .made: cut.pageUrl ?? cut.runUrl != nil
            }
        }

        @ViewBuilder private func foot(_ cut: Cut) -> some View {
            switch cut.state {
            case .waiting:
                notices
                Button("Cancel the cut") { cancel(cut) }.buttonStyle(.quiet).disabled(mac.isGone || isSending)
            case .failed:
                notices
                ButtonRow {
                    if let url = cut.runUrl { link("Open the build", url) }
                    Button("Cut again") {
                        frame.push(CutRoute(mac: mac.id, project: cut.project, again: .init(name: cut.name, notes: cut.notes)))
                    }
                    .buttonStyle(.main)
                    .disabled(mac.isGone)
                }
            case .building: if let url = cut.runUrl { link("Open the build", url) }
            case .out, .made: if let url = cut.pageUrl { link("Open its page", url) } else if let url = cut.runUrl { link("Open the build", url) }
            }
        }

        @ViewBuilder private var notices: some View {
            if let lost = Lost.item(on: mac.reading) {
                Notice(lost, tone: .idle)
            } else if let failure {
                Notice(failure, tone: .failed, icon: .stop) { if let cut = pages.cut { Button("Cancel the cut") { cancel(cut) } } }.buttonStyle(.words)
            }
        }

        private func link(_ title: String, _ url: String) -> some View {
            Button { if let url = URL(string: url) { openURL(url) } } label: {
                HStack(spacing: Space.related) {
                    Text(title)
                    Glyph(.open, 20)
                }
            }
            .buttonStyle(.quiet)
            .accessibilityAddTraits(.isLink)
        }

        private func cancel(_ cut: Cut) {
            guard case let .waiting(after) = cut.state, !isSending else { return }
            isSending = true
            failure = nil
            Task {
                defer { isSending = false }
                do throws(MacError) {
                    _ = try await mac.perform(.cancelRelease(project: cut.project))
                    Haptic.sent.play()
                    frame.paths[frame.tab] = nil
                    // Without anything to wait for it would be cut at once, which isn't what was taken back.
                    let refs = after.filter { $0.state != "dead" }.map(\.ref)
                    guard refs.count == after.count, !refs.isEmpty else { return }
                    let again = Action.cutRelease(cut.name, project: cut.project, notes: cut.notes, .after(refs))
                    frame.offer(Undo(text: "\(cut.name) won’t be cut") { [mac, frame] in frame.cutAgain(cut.name, again, on: mac) })
                } catch {
                    guard let why = error.words(on: mac.name) else { return }
                    failure = "Not cancelled. \(why)"
                    Haptic.refused.play()
                }
            }
        }
    }
}

/// What a release's page reads: the project's releases, and the release itself when it's older than those.
@MainActor @Observable
final class Pages {
    private var all: Page<Releases>?
    private var one: Page<Release>?
    /// It was read, so what isn't there isn't on the Mac.
    private var isSettled = false
    @ObservationIgnored private let route: ReleaseRoute
    @ObservationIgnored private let mac: MacStore

    init(_ route: ReleaseRoute, on mac: MacStore) {
        self.route = route
        self.mac = mac
        if let project = route.project { all = mac.releases(project: project) }
        if let ref = route.ref { one = mac.release(ref, project: route.project ?? "") }
    }

    var cut: Cut? { all?.value?.cut(ref: route.ref, name: route.name) ?? one?.value.map(Cut.init) }
    var isGone: Bool { isSettled && cut == nil && mac.isConnected }

    func settle() async {
        await refresh()
        // An alert names only the release. Its events name the project.
        if all == nil, let project = one?.value?.project { all = mac.releases(project: project) }
        isSettled = true
    }

    func refresh() async {
        await all?.refresh()
        await one?.refresh()
    }
}

extension Frame {
    /// Sets a cancelled cut again. When the Mac doesn't take it, the same bar says so and offers it once more.
    func cutAgain(_ name: String, _ action: Action<Done>, on mac: MacStore) {
        Task {
            do throws(MacError) {
                _ = try await mac.perform(action)
                Haptic.sent.play()
            } catch {
                Haptic.refused.play()
                let why = error.words(on: mac.name).map { " \($0)" } ?? ""
                offer(Undo(text: "\(name) still won’t be cut.\(why)", verb: "Try again") { self.cutAgain(name, action, on: mac) })
            }
        }
    }
}
