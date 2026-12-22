import SwiftUI

struct GoalPage: View {
    enum Part: String, CaseIterable { case tasks = "Tasks", about = "About", attachments = "Attachments" }
    enum Sheet: Identifiable { case time, stop, waves; var id: Self { self } }

    let mac: MacStore
    let ref: String
    @Environment(Frame.self) private var frame
    @State private var page: Page<Goal>
    @State private var tasks: Listing<TaskRow>
    @State private var needs: Listing<NeedsItem>
    @State private var attachments: Listing<Attachment>
    @State private var file = AttachedFile()
    @State private var doing = Doing()
    @State private var part = Part.tasks
    @State private var sheet: Sheet?
    @State private var open: [Int: Bool] = [:]
    @State private var showsDone = false
    @State private var target: Int?

    init(mac: MacStore, ref: String) {
        self.mac = mac
        self.ref = ref
        _page = State(initialValue: mac.goal(ref))
        _tasks = State(initialValue: mac.tasks(goal: ref))
        _needs = State(initialValue: mac.needs())
        _attachments = State(initialValue: mac.attachments(of: ref))
    }

    var body: some View {
        if let goal = page.value { whole(goal) } else {
            WorkMissing(mac: mac, what: "goal", trouble: page.trouble, refresh: page.refresh)
        }
    }

    private func whole(_ goal: Goal) -> some View {
        let clock = mac.clock, standing = GoalStanding(goal.row, needs: needs.isLoaded && !needs.hasMore ? needs.rows : nil)
        let look = standing.look(goal.row, clock)
        return WorkFrame(
            mac: mac, title: goal.name, tone: look.tone, buttons: buttons(goal, standing), doing: doing,
            stop: goal.rest.can.contains(.stop) ? ("Stop all", { ask(.stop) }) : nil,
            jump: part == .tasks ? jump(goal) : nil, target: $target, refresh: refresh
        ) {
            WorkField(
                look: look, count: goal.done > 0 ? "\(goal.done) of \(goal.total)" : GoalStanding.tasks(goal.total), title: goal.name,
                sentence: standing.state == .done ? goal.rest.result : standing.sentence(goal.row, clock), meta: meta(goal, clock)
            ) { EmptyView() }
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier("goal.field")
            if goal.total > 0 { GoalThread(goal.row, tone: look.tone) }
        } content: {
            PartPicker(part: $part)
            switch part {
            case .tasks:
                GoalTasks(
                    mac: mac, goal: goal, tasks: tasks, clock: clock, open: $open, showsDone: $showsDone, pickWave: { ask(.waves) }
                )
            case .about: AboutGoal(mac: mac, goal: goal, isDone: standing.state == .done)
            case .attachments: AttachmentRows(mac: mac, list: attachments, file: file, clock: clock)
            }
        }
        .onChange(of: look.word) { doing.moved() }
        .shows(file)
        .opens($sheet) { sheet in
            switch sheet {
            case .time:
                StartTimeSheet(of: .goal, clock: clock, hours: mac.mac?.hours, current: goal.startAt) { time in
                    doing.perform(.setTime, on: mac) { .run(ref, at: .at(time)) }
                } remove: {
                    doing.perform(.dropTime, on: mac) { .unscheduleGoal(ref) }
                }
            case .stop:
                StopSheet(goal: goal.row, standing, clock: clock) { doing.perform(.stopAll, on: mac) { .stop([ref]) } }
            case .waves:
                WaveSheet(waves: goal.rest.waves) { wave in
                    self.sheet = nil
                    showsDone = true
                    open[wave] = true
                    target = wave
                }
            }
        }
    }

    private func meta(_ goal: Goal, _ clock: MacClock) -> String {
        [goal.ref, goal.project, frame.name(of: mac), goal.finishedAt.map { "Finished \(Lost.time($0, now: clock.now, calendar: clock.calendar))" }]
            .compactMap(\.self).joined(separator: " · ")
    }

    private func jump(_ goal: Goal) -> (title: String, press: () -> Void)? {
        guard goal.rest.waves.count > 4, let current = GoalTasks.current(goal.rest.waves) else { return nil }
        return (GoalTasks.place(current, goal.rest.waves), { ask(.waves) })
    }

    private func ask(_ one: Sheet) {
        Haptic.press.play()
        sheet = one
    }

    private func refresh() async {
        await page.refresh()
        await tasks.refresh()
        await needs.refresh()
    }

    // MARK: - What can be done

    func buttons(_ goal: Goal, _ standing: GoalStanding) -> [WorkButton] {
        let can = Set(goal.rest.can)
        let pause = can.contains(.pause) ? WorkButton(title: "Pause") { doing.perform(.pause, on: mac) { .pause(ref) } } : nil
        let resume = can.contains(.unpause) ? WorkButton(title: "Resume", face: true) { doing.perform(.resume, on: mac) { .unpause(ref) } } : nil
        let second = pause ?? resume
        func main(_ title: String, face: Bool = false, opens: Bool = false, _ press: @escaping @MainActor () -> Void) -> WorkButton {
            WorkButton(title: title, isMain: true, face: face, opens: opens, press: press)
        }
        let run = can.contains(.run) ? main(goal.done + goal.failed > 0 ? "Run the rest" : "Run now", face: true) {
            doing.perform(.run, on: mac) { .run(ref) }
        } : nil
        let later = can.contains(.runAt) ? WorkButton(title: goal.startAt == nil ? "Run later" : "Change time") { ask(.time) } : nil

        let all: [WorkButton?] = switch standing.state {
        case .needs: [second, main("Answer", opens: true) { frame.answer(standing.item?.key ?? goal.rest.needsKey, on: mac) }]
        case .design: [second, main("See the design", opens: true) { frame.answer(standing.item?.key ?? goal.rest.needsKey, on: mac) }]
        case .failed: [second, failedTask(standing).map { task in main("See what failed", opens: true) { frame.open(WorkPlace(mac, .task(task))) } }]
        case .closed:
            [second, can.contains(.restart) ? main("Restart", face: true) { doing.perform(.restart, on: mac) { .restart(ref) } } : nil]
        case .review: [resume, carryOn(goal, standing, main)]
        case .held: [second, main("Run now anyway", face: true) { doing.perform(.anyway, on: mac) { .run(ref, pastLimit: true) } }]
        case .paused: [resume.map { WorkButton(title: $0.title, isMain: true, face: true, press: $0.press) }]
        case .working, .starting, .waiting: [pause]
        case .ready, .part, .scheduled: [later, run]
        case .done: []
        }
        return all.compactMap(\.self)
    }

    private func failedTask(_ standing: GoalStanding) -> String? {
        if let item = standing.item, item.kind == .failed, let ref = item.ref { return ref }
        return tasks.rows.first(where: \.failed)?.ref
    }

    /// The review of a wave is over: the next may start.
    private func carryOn(
        _ goal: Goal, _ standing: GoalStanding, _ main: (String, Bool, Bool, @escaping @MainActor () -> Void) -> WorkButton
    ) -> WorkButton? {
        guard let item = standing.item, let wave = item.wave, item.can.contains(.continue) else { return nil }
        let face = item.faceId.contains(.continue)
        return main("Continue", face, false) { doing.perform(.carryOn, on: mac) { .continueWave(ref, wave, for: item.key, face: face) } }
    }
}

/// A page whose thing can't be shown: not read yet, or gone.
struct WorkMissing: View {
    let mac: MacStore
    let what: String
    let trouble: MacError?
    let refresh: () async -> Void

    var body: some View {
        ScrollView {
            if case let .refused(refusal) = trouble, refusal.status == 404 {
                QuietBlock(title: "This \(what) is gone", text: "It’s no longer on \(mac.name).")
            } else if let lost = Lost.item(on: mac.reading) {
                Notice(lost, tone: .idle) { Button("Try again") { mac.tryNow() } }.buttonStyle(.words).banner(on: .plain).padding(Space.gutter)
            } else if trouble != nil {
                Notice("This \(what) can’t be read.", tone: .failed, icon: .stop) { Button("Try again") { Task { await refresh() } } }
                    .buttonStyle(.words).banner(on: .plain).padding(Space.gutter)
            } else {
                SkeletonRows()
            }
        }
        .safeAreaInset(edge: .top, spacing: 0) {
            BackButton().frame(maxWidth: .infinity, minHeight: Size.button, alignment: .leading).padding(.horizontal, Space.gutter)
        }
        .background(Palette.surface)
        .background { SwipeBack() }
    }
}

/// The parts of a goal's page.
private struct PartPicker: View {
    @Binding var part: GoalPage.Part

    var body: some View {
        ViewThatFits(in: .horizontal) {
            line(GoalPage.Part.allCases)
            VStack(alignment: .leading, spacing: Space.inside) {
                line(GoalPage.Part.allCases.dropLast())
                line(GoalPage.Part.allCases.suffix(1))
            }
            VStack(alignment: .leading, spacing: Space.inside) { words(GoalPage.Part.allCases) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        // The words line up with the rest of the page, not the pill behind them.
        .padding(.leading, Space.gutter - Space.item).padding(.trailing, Space.gutter).padding(.top, Space.item)
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier("goal.sections")
    }

    private func line(_ parts: some RandomAccessCollection<GoalPage.Part>) -> some View { HStack(spacing: Space.inside) { words(parts) } }

    private func words(_ parts: some RandomAccessCollection<GoalPage.Part>) -> some View {
        ForEach(parts, id: \.self) { one in
            let isCurrent = one == part
            Button {
                Haptic.choose.play()
                part = one
            } label: {
                Text(one.rawValue).type(isCurrent ? .bold : .strong).lineLimit(1)
                    .foregroundStyle(isCurrent ? Palette.text : Palette.faint)
                    .padding(.horizontal, Space.item)
                    .frame(minHeight: Size.hit)
                    .background(isCurrent ? Palette.sunken : .clear, in: .capsule)
                    .contentShape(.capsule)
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(isCurrent ? .isSelected : [])
        }
    }
}

private struct AboutGoal: View {
    let mac: MacStore
    let goal: Goal
    let isDone: Bool

    var body: some View {
        if !isDone, let why = goal.tldr, !why.isEmpty {
            WorkPart("What it’s for", id: "goal.about.why") { Text(why).type(.body).foregroundStyle(Palette.prose).padding(.horizontal, Space.gutter) }
        }
        if let outcome = goal.rest.outcome, !outcome.isEmpty {
            WorkPart("Done when", id: "goal.about.done") {
                FoldedText(mac: mac, ref: goal.ref, field: "outcome", text: outcome, isCut: goal.rest.cut.contains("outcome"))
                    .padding(.horizontal, Space.gutter)
            }
        }
        WorkPart("How it runs", id: "goal.about.settings") {
            VStack(alignment: .leading, spacing: 0) {
                Text("Order").type(.meta).foregroundStyle(Palette.faint)
                Text(goal.rest.waves.count > 1 ? "One wave at a time" : "All at once, as places free up").type(.body).foregroundStyle(Palette.text)
            }
            .padding(.horizontal, Space.gutter)
            .accessibilityElement(children: .combine)
        }
    }
}
