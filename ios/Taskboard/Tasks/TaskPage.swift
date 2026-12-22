import SwiftUI

struct TaskPage: View {
    enum Sheet: Identifiable { case time, stop; var id: Self { self } }

    let mac: MacStore
    let ref: String
    @Environment(Frame.self) private var frame
    @Environment(\.openURL) private var openURL
    @State private var page: Page<BoardTask>
    @State private var history: Listing<HistoryEntry>
    @State private var attachments: Listing<Attachment>
    @State private var needs: Listing<NeedsItem>
    /// The tasks it's among, once its goal is known.
    @State private var beside: Listing<TaskRow>?
    @State private var file = AttachedFile()
    @State private var doing = Doing()
    @State private var sheet: Sheet?
    @State private var showsHistory = false

    init(mac: MacStore, ref: String) {
        self.mac = mac
        self.ref = ref
        _page = State(initialValue: mac.task(ref))
        _history = State(initialValue: mac.history(of: ref))
        _attachments = State(initialValue: mac.attachments(of: ref))
        _needs = State(initialValue: mac.needs())
    }

    var body: some View {
        if let task = page.value { whole(task) } else {
            WorkMissing(mac: mac, what: "task", trouble: page.trouble, refresh: page.refresh)
        }
    }

    private func whole(_ task: BoardTask) -> some View {
        let clock = mac.clock, before = Self.before(task.row, beside?.rows ?? [])
        let standing = TaskStanding(task.row, isAfter: !before.isEmpty), look = standing.look(task.row, clock)
        return WorkFrame(
            mac: mac, title: task.title, tone: look.tone, buttons: buttons(task, standing), doing: doing,
            stop: task.rest.can.contains(.stop) && standing.isLive ? ("Stop", { ask(.stop) }) : nil, refresh: refresh
        ) {
            WorkField(
                look: aged(look, task, standing), title: task.title, sentence: sentence(task, standing, before),
                meta: [task.ref, task.project, frame.name(of: mac)].compactMap(\.self).joined(separator: " · ")
            ) {
                if let goal = task.goal {
                    GoalLinkButton(goal: goal, mac: mac)
                    .accessibilityIdentifier("task.goal-link")
                }
            }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("task.field")
            if let beside, beside.isLoaded, beside.rows.count > 1 {
                GoalThread(segments: beside.rows.map { Self.segment($0, isHere: $0.ref == ref) }, tone: look.tone)
            }
        } content: {
            sections(task, standing, before, clock)
        }
        .onChange(of: task.goal?.ref, initial: true) { _, goal in beside = goal.map { mac.tasks(goal: $0) } }
        .task(id: beside?.rows.count) { if let beside, beside.hasMore { await beside.more() } }
        .onChange(of: look.word) { doing.moved() }
        .shows(file)
        .sheet(item: $sheet) { sheet in
            switch sheet {
            case .time:
                StartTimeSheet(of: .task, clock: clock, hours: mac.mac?.hours, current: task.startAt) { time in
                    doing.perform(.setTime, on: mac) { .start(ref, at: .at(time)) }
                } remove: {
                    doing.perform(.dropTime, on: mac) { .unscheduleTask(ref) }
                }
            case .stop: StopSheet { doing.perform(.stop, on: mac) { .stop([ref]) } }
            }
        }
    }

    // MARK: - Its parts

    @ViewBuilder private func sections(_ task: BoardTask, _ standing: TaskStanding, _ before: [TaskRow], _ clock: MacClock) -> some View {
        if standing == .after {
            WorkPart("Waiting for", id: "task.waiting") {
                ForEach(before.prefix(5)) { one in WorkLink(mac, .task(one.ref)) { TaskLine(task: one, clock: clock) } }
                if before.count > 5 {
                    Text("And \(before.count - 5) more").type(.meta).foregroundStyle(Palette.faint).padding(.horizontal, Space.gutter)
                }
            }
        }
        if standing == .failed, let why = task.latest ?? task.rest.result {
            WorkPart("What stopped it", id: "task.why") {
                Text(why).type(.body).foregroundStyle(Palette.text).textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading).modifier(Sunken())
            }
        }
        if standing == .done, let result = task.rest.result, !result.isEmpty {
            WorkPart("Result", id: "task.result") {
                FoldedText(mac: mac, ref: ref, field: "result", text: result, isCut: task.rest.cut.contains("result")).padding(.horizontal, Space.gutter)
            }
        }
        if let pr = task.row.pr { WorkPart("Pull request", id: "task.pr") { pull(pr, task.rest.pull) } }
        if let detail = task.rest.detail, !detail.isEmpty {
            WorkPart("What to do", id: "task.detail") {
                FoldedText(mac: mac, ref: ref, field: "detail", text: detail, isCut: task.rest.cut.contains("detail")).padding(.horizontal, Space.gutter)
            }
        }
        if task.rest.attachments > 0 {
            WorkPart("Attachments", id: "task.atts") { AttachmentRows(mac: mac, list: attachments, file: file, clock: clock) }
        }
        if !history.rows.isEmpty {
            WorkPart("History", id: "task.history") {
                LazyVStack(alignment: .leading, spacing: 0) {
                    ForEach(showsHistory ? history.rows : Array(history.rows.prefix(3))) { one in
                        VStack(alignment: .leading, spacing: 0) {
                            Text(.said(one.text)).type(.body).foregroundStyle(Palette.text)
                            Text("\(one.who) · \(Lost.time(one.at, now: clock.now, calendar: clock.calendar))").type(.meta).foregroundStyle(Palette.faint)
                        }
                        .padding(.horizontal, Space.gutter).padding(.vertical, Space.related)
                        .accessibilityElement(children: .combine)
                    }
                    if !showsHistory, history.total > 3 {
                        Button("Show \(history.total - 3) older") { showsHistory = true }.buttonStyle(.words).padding(.leading, Space.related)
                    } else if showsHistory, history.hasMore {
                        SkeletonRows(count: 1).task(id: history.rows.count) { await history.more() }
                    }
                }
            }
        }
    }

    @ViewBuilder private func pull(_ row: TaskRow.PR, _ rest: TaskRest.PR?) -> some View {
        VStack(alignment: .leading, spacing: Space.inside) {
            ForEach(Self.checks(row, rest), id: \.word) { one in
                HStack(alignment: .top, spacing: Space.item) {
                    LineGlyph(one.icon, .body).foregroundStyle(one.tone.colour)
                    Text(one.word ?? "").type(.body).foregroundStyle(Palette.text)
                }
                .accessibilityElement(children: .combine)
            }
        }
        .padding(.horizontal, Space.gutter)
        if let link = rest?.url.flatMap(URL.init(string:)), link.scheme == "https" {
            Button { openURL(link) } label: {
                HStack(spacing: Space.related) {
                    Text("#\(row.num)" + (rest?.title.map { " \($0)" } ?? "")).type(.strong).multilineTextAlignment(.leading)
                    Glyph(.open, 20)
                }
                .foregroundStyle(Palette.link)
                .frame(maxWidth: .infinity, minHeight: Size.hit, alignment: .leading)
                .padding(.horizontal, Space.gutter)
            }
            .buttonStyle(.wholeRow)
            .accessibilityHint("Opens in GitHub")
        }
    }

    static func checks(_ row: TaskRow.PR, _ rest: TaskRest.PR?) -> [Appearance] {
        // What it took to get there no longer matters.
        if let label = rest?.label, label.hasPrefix("Merged") { return [.init(word: label, icon: .tick, tone: .done)] }
        var all: [Appearance] = []
        switch row.checks {
        case "pass": all.append(.init(word: "Checks passed", icon: .tick, tone: .done))
        case "pending": all.append(.init(word: "Checks running", icon: .work, tone: .working))
        case "fail":
            let names = rest?.failing ?? []
            all += names.isEmpty ? [.init(word: "Checks failed", icon: .stop, tone: .failed)]
                : names.map { .init(word: "Check failed: \($0)", icon: .stop, tone: .failed) }
        // The Mac watches for checks that haven't been posted yet.
        default: if rest?.label == "Watching checks" { all.append(.init(word: "Checks running", icon: .work, tone: .working)) }
        }
        switch row.review {
        case "approved": all.append(.init(word: "Approved", icon: .tick, tone: .done))
        case "changes": all.append(.init(word: "Changes asked for", icon: .again, tone: .needs))
        case "pending": all.append(.init(word: "Waiting for review", icon: .hour, tone: .idle))
        default: break
        }
        return all.isEmpty ? [rest?.label].compactMap(\.self).map(stage) : all
    }

    /// Where the Mac says a pull request is, before it knows of any check or review.
    private static func stage(_ label: String) -> Appearance {
        switch label {
        case "Fixing checks", "Rebasing", "Addressing comments": .init(word: label, icon: .work, tone: .working)
        case "Checks failed": .init(word: label, icon: .stop, tone: .failed)
        case "Needs you to fix checks", "Stuck: no reviewers": .init(word: label, icon: .warn, tone: .needs)
        case "Asking for reviews", "Awaiting review", "Awaiting re-review": .init(word: "Waiting for review", icon: .hour, tone: .idle)
        case "Ready to merge": .init(word: label, icon: .tick, tone: .done)
        case "Closed": .init(word: label, icon: .no, tone: .idle)
        default: .init(word: label, icon: .hour, tone: .idle)
        }
    }

    /// The unfinished tasks of its goal's earlier waves.
    static func before(_ task: TaskRow, _ all: [TaskRow]) -> [TaskRow] {
        guard let wave = task.wave else { return [] }
        return all.filter { $0.ref != task.ref && $0.status != .done && ($0.wave ?? .max) < wave }
    }

    static func segment(_ task: TaskRow, isHere: Bool) -> GoalThread.Segment {
        if isHere { return .current }
        return switch TaskStanding(task) {
        case .done: .done
        case .working, .starting: .running
        default: .waiting
        }
    }

    /// `Working 24m`, `Failed 5m ago`.
    private func aged(_ look: Appearance, _ task: BoardTask, _ standing: TaskStanding) -> Appearance {
        var look = look
        switch standing {
        case .working: if let since = task.rest.startedAt { look.word? += " \(Ago.length(since, .now))" }
        case .failed, .closed, .stopped: look.word? += " \(Ago.words(task.updatedAt, .now).lowercased())"
        case .done: if let at = task.rest.finishedAt { look.word? += " \(Ago.words(at, .now).lowercased())" }
        default: break
        }
        return look
    }

    private func sentence(_ task: BoardTask, _ standing: TaskStanding, _ before: [TaskRow]) -> String? {
        switch standing {
        case .after: "Starts after \(before.count == 1 ? "one other task" : "\(before.count) other tasks")"
        // It's said in full further down.
        case .failed: nil
        case .planned: task.goal == nil ? nil : task.waiting ?? "Its goal hasn’t been run"
        default: standing.line(task.row)
        }
    }

    // MARK: - What can be done

    func buttons(_ task: BoardTask, _ standing: TaskStanding) -> [WorkButton] {
        let can = Set(task.rest.can)
        func again(_ title: String, isMain: Bool) -> WorkButton? {
            guard can.contains(.start) else { return nil }
            return WorkButton(title: title, isMain: isMain, face: true) { doing.perform(.start, on: mac) { .start(ref) } }
        }
        func resume(_ title: String) -> WorkButton? {
            guard can.contains(.resume) else { return nil }
            return WorkButton(title: title, isMain: true, face: true) { doing.perform(.resume, on: mac) { .resume(ref, .reopen) } }
        }
        let later = can.contains(.startAt) ? WorkButton(title: task.startAt == nil ? "Start later" : "Change time") { ask(.time) } : nil
        let all: [WorkButton?] = switch standing {
        case .needs: [WorkButton(title: "Answer", isMain: true, opens: true) { frame.answer(task.rest.needsKey, on: mac) }]
        case .design: [WorkButton(title: "See the design", isMain: true, opens: true) { frame.answer(task.rest.needsKey, on: mac) }]
        case .failed:
            [goOn(task), can.contains(.tryAgain) ? WorkButton(title: "Try again", isMain: true, face: true) {
                doing.perform(.tryAgain, on: mac) { .tryAgain(ref) }
            } : again("Start again", isMain: true)]
        case .closed: [goOn(task), resume("Restart")]
        case .stopped: [again("Start again", isMain: false), resume("Resume")]
        case .held:
            [can.contains(.start) ? WorkButton(title: "Start now anyway", isMain: true, face: true) {
                doing.perform(.anyway, on: mac) { .start(ref, pastLimit: true) }
            } : nil]
        case .scheduled, .queued, .planned: [later, again("Start now", isMain: true)]
        case .done, .working, .starting, .after: []
        }
        return all.compactMap(\.self)
    }

    /// Its goal waits because of it, and may leave it behind.
    private func goOn(_ task: BoardTask) -> WorkButton? {
        guard let goal = task.goal?.ref, let item = needs.rows.first(where: { $0.kind == .stage && $0.ref == goal && $0.can.contains(.continue) }),
              let wave = item.wave, wave == task.wave
        else { return nil }
        let face = item.faceId.contains(.continue)
        return WorkButton(title: "Go on without it", face: face) {
            doing.perform(.carryOn, on: mac) { .continueWave(goal, wave, for: item.key, face: face) }
        }
    }

    private func ask(_ one: Sheet) {
        Haptic.press.play()
        sheet = one
    }

    private func refresh() async {
        await page.refresh()
        await history.refresh()
        await beside?.refresh()
    }
}

/// From a thing to the goal it's in.
struct GoalLinkButton: View {
    let goal: GoalLink
    let mac: MacStore
    @Environment(Frame.self) private var frame

    var body: some View {
        Button { frame.open(WorkPlace(mac, .goal(goal.ref))) } label: {
            HStack(spacing: Space.related) {
                Glyph(.goals, 16)
                Text(goal.name).type(.metaStrong).multilineTextAlignment(.leading)
                Glyph(.go, 16)
            }
            .foregroundStyle(Palette.text).frame(minHeight: Size.hit).contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHint("Opens its goal")
    }
}
