import Observation
import SwiftUI

/// Every project that has releases, on the Macs that are shown.
@MainActor @Observable
final class Shipping {
    struct Line: Identifiable {
        let mac: MacStore
        let project: String
        let page: Page<Releases>
        var id: String { "\(mac.id) \(project)" }
        /// Nil until it's read.
        @MainActor var releases: Releases? { page.value.flatMap { $0.on ? $0 : nil } }
    }

    private(set) var lines: [Line] = []

    func follow(_ projects: [Together<Project>.Placed]) {
        lines = projects.filter(\.item.releases).map { one in
            lines.first { $0.mac === one.mac && $0.project == one.item.name }
                ?? Line(mac: one.mac, project: one.item.name, page: one.mac.releases(project: one.item.name))
        }
    }

    func refresh() async {
        for line in lines where line.mac.isConnected { await line.page.refresh() }
    }
}

struct ReleasesTab: View {
    @Environment(Frame.self) private var frame
    @State private var projects = Together<Project>({ $0.projects() }) { $0.name < $1.name }
    @State private var shipping = Shipping()
    @State private var isChoosing = false
    @AppStorage("releases-of") private var chosen = ""

    var body: some View {
        let lines = shipping.lines, line = lines.first { $0.id == chosen } ?? lines.first
        let now = lines.compactMap { line in line.releases?.current.map { (line, $0) } }
        let isEmpty = line?.releases.map { ($0.unreleased ?? 0) == 0 && $0.current == nil } ?? true
        TabPage(.releases, tone: isEmpty || !now.isEmpty ? .plain : .release, refresh: refresh) {
            UnreadMacs(projects.unreadable, retry: refresh)
            if let line {
                if !now.isEmpty {
                    GroupHeading(title: "In progress")
                    ForEach(now, id: \.0.id) { ReleaseRow(cut: $0.1, line: $0.0, isNamed: true) }
                }
                ReleaseLead(line: line, isMany: lines.count > 1, isEmpty: isEmpty) { isChoosing = true }
                    .padding(.top, now.isEmpty ? 0 : Space.gutter)
                if let releases = line.releases {
                    ProjectReleases(line: line, releases: releases).id(line.id)
                } else if line.page.value == nil, !line.mac.isGone {
                    SkeletonRows(count: 3)
                }
            } else if projects.isLoading {
                SkeletonRows()
            } else if !projects.isUnknown {
                QuietBlock(title: "No releases yet", text: "Turn releases on for a project on your Mac, and they’re cut from here.")
            }
        }
        .following(projects)
        .onChange(of: projects.rows.map { "\($0.id) \($0.item.releases)" }, initial: true) { shipping.follow(projects.rows) }
        .task(id: projects.hasMore) { if projects.hasMore { await projects.more() } }
        .opens($isChoosing) {
            SheetFrame("Project") {
                ForEach(lines) { one in
                    Choice(
                        icon: .releases, title: one.project, about: .joined(one.releases?.summary, frame.name(of: one.mac)), isChosen: one.id == line?.id
                    ) {
                        Haptic.choose.play()
                        chosen = one.id
                        isChoosing = false
                    }
                }
            }
        }
    }

    private func refresh() async {
        await projects.refresh()
        await shipping.refresh()
    }
}

extension String {
    static func joined(_ parts: String?...) -> String? {
        let parts = parts.compactMap(\.self).filter { !$0.isEmpty }
        return parts.isEmpty ? nil : parts.joined(separator: " · ")
    }
}

extension Releases {
    /// The project in a few words, where one is chosen.
    var summary: String {
        guard let current else {
            let count = unreleased ?? 0
            return count == 0 ? "Everything is out" : "\(changes(count)) to release"
        }
        return switch current.state {
        case .failed: "\(current.name) failed"
        case let .waiting(after): "\(current.name) waiting for \(after.count == 1 && after[0].ref.hasPrefix("T") ? "a task" : "a goal")"
        default: "\(current.name) building"
        }
    }

    /// The tab's own sentence.
    var lead: String {
        let count = unreleased ?? 0
        if let current { return "\(changes(count)) in \(current.name)" }
        guard count > 0 else { return last.map { "Everything finished is out in \($0.name)" } ?? "Nothing to release yet" }
        return last.map { "\(changes(count)) since \($0.name)" } ?? "\(changes(count)) to release"
    }
}

/// What can go out, and the button that sends it.
private struct ReleaseLead: View {
    let line: Shipping.Line
    let isMany: Bool
    let isEmpty: Bool
    let choose: () -> Void
    @Environment(Frame.self) private var frame

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            let name = Text(line.project).type(.bold).foregroundStyle(Palette.text)
            if isMany {
                Button(action: choose) {
                    HStack(spacing: Space.inside) {
                        name.multilineTextAlignment(.leading)
                        Glyph(.down, 16).foregroundStyle(Palette.faint)
                    }
                    .frame(minHeight: Size.hit)
                    .contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityHint("Chooses another project")
            } else {
                name.frame(minHeight: Size.hit)
            }
            if let releases = line.releases {
                Text(releases.lead).type(.title).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                if releases.current == nil, !isEmpty {
                    Button("Cut a release") { frame.push(CutRoute(mac: line.mac.id, project: line.project)) }
                        .buttonStyle(.main)
                        .disabled(line.mac.isGone)
                        .padding(.top, Space.gutter)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.related)
        .padding(.bottom, Space.gutter)
        .background((isEmpty ? Tone.plain : .release).tint)
    }
}

/// One project's work that isn't out, and its other releases.
private struct ProjectReleases: View {
    let line: Shipping.Line
    let releases: Releases
    @State private var contents: ReleaseContents
    /// Those before the ones the page has.
    @State private var older: [Releases.Made] = []
    @State private var hasOlder: Bool?
    @State private var isReading = false

    init(line: Shipping.Line, releases: Releases) {
        self.line = line
        self.releases = releases
        _contents = State(wrappedValue: ReleaseContents("unreleased", project: line.project, on: line.mac))
    }

    var body: some View {
        if !contents.list.rows.isEmpty {
            GroupHeading(title: "Not released yet")
            WorkList(contents: contents)
        }
        let first = releases.earlier, known = Set(first.map(\.id)), earlier = first + older.map(Cut.init).filter { !known.contains($0.id) }
        if !earlier.isEmpty {
            GroupHeading(title: "Earlier")
            ForEach(earlier) { ReleaseRow(cut: $0, line: line, isNamed: false) }
            if hasOlder ?? releases.more ?? false {
                Button("Show older") { Task { await more() } }
                    .buttonStyle(.words)
                    .disabled(isReading || line.mac.isGone)
                    .padding(.horizontal, Space.related)
            }
        }
        Color.clear.frame(height: Space.gutter)
    }

    private func more() async {
        guard let last = older.last?.id ?? releases.releases?.last?.id else { return }
        isReading = true
        defer { isReading = false }
        guard let page = try? await line.mac.read(.releases(project: line.project, before: last)) else { return }
        older += page.releases ?? []
        hasOlder = page.more ?? false
    }
}

private struct ReleaseRow: View {
    let cut: Cut
    let line: Shipping.Line
    /// It stands apart from its project, so it says whose it is.
    let isNamed: Bool
    @Environment(Frame.self) private var frame

    var body: some View {
        Button { frame.push(ReleaseRoute(mac: line.mac.id, project: line.project, ref: cut.ref, name: cut.name)) } label: {
            TimelineView(.everyMinute) { time in
                ItemRow(
                    cut.icon, cut.tone, title: cut.name,
                    about: .about(cut.word(now: time.date), cut.tone, isNamed ? line.project : nil, isNamed ? frame.name(of: line.mac) : nil), leads: true
                )
            }
        }
        .buttonStyle(.wholeRow)
    }
}
