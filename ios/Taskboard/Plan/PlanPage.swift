import SwiftUI

/// A goal's plan: Claude making it, then all of it to read, and running it.
struct PlanPage: View {
    let place: PlanPlace
    @Environment(Frame.self) private var frame
    @State private var model: PlanModel?

    var body: some View {
        Group {
            if let model {
                PlanContents(model: model)
            } else {
                // Its Mac was removed.
                WorkPage(head: nil, refresh: {}) {} content: {} actions: {}
            }
        }
        .onAppear { if model == nil, let mac = frame.macs[place.mac] { model = PlanModel(place, on: mac, in: frame) } }
    }
}

private struct PlanContents: View {
    let model: PlanModel
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isMoreOpen = false

    var body: some View {
        let reading = model.reading
        WorkPage(
            head: model.isGone ? gone : model.isUnread ? nil : head(reading), refresh: model.refresh,
            more: model.isUnread || reading.more.isEmpty ? nil : { isMoreOpen = true }
        ) {
            if !model.isUnread {
                if model.goal == nil {
                    GoalThread(segments: [reading.stage == .stopped ? .current : .running], tone: reading.look.tone)
                } else if let goal = model.goal?.value {
                    GoalThread(segments: GoalThread.segments(of: goal.row), tone: reading.look.tone)
                }
            }
        } content: {
            LazyVStack(alignment: .leading, spacing: Space.group) {
                if model.isUnread {
                    if !model.isGone { SkeletonLines(widths: [1, 0.92, 0.7]) }
                } else if let goal = model.goal?.value {
                    plan(goal, reading)
                } else {
                    making(reading)
                }
            }
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.group)
        } actions: {
            actions(reading)
        }
        .animation(.move.still(reduceMotion), value: reading.stage)
        .onChange(of: model.plan?.value) { withAnimation(.move.still(reduceMotion)) { model.planChanged() } }
        .sheet(isPresented: $isMoreOpen) { PlanMore(model: model, acts: reading.more) }
    }

    // MARK: - The head

    private var gone: WorkHead {
        WorkHead(icon: .goals, state: "No longer there", tone: .plain, title: "This plan was dropped", bar: "", about: model.mac.name)
    }

    private func head(_ reading: PlanReading) -> WorkHead {
        let goal = model.goal?.value, plan = model.plan?.value
        let about = [goal?.ref, goal?.project ?? plan?.project, frame.name(of: model.mac)].compactMap(\.self).joined(separator: " · ")
        return WorkHead(
            icon: reading.look.icon, state: reading.look.word ?? "", tone: reading.look.tone,
            title: goal?.name ?? "“\(plan?.words.trimmed ?? "")”", bar: goal?.name ?? "New goal", about: about
        )
    }

    // MARK: - Being planned

    @ViewBuilder private func making(_ reading: PlanReading) -> some View {
        if reading.stage == .stopped {
            if let error = model.plan?.value?.error {
                WorkSection("Why it stopped") { Text(error).type(.body).foregroundStyle(Palette.prose) }
            }
        } else {
            VStack(alignment: .leading, spacing: 0) {
                ForEach(Array(model.steps.enumerated()), id: \.offset) { place, step in
                    HStack(alignment: .firstTextBaseline, spacing: Space.item) {
                        TaskPip(tone: place == model.steps.count - 1 ? .working : .done)
                        Text(step).type(.body).foregroundStyle(Palette.prose)
                    }
                    .padding(.vertical, Space.related)
                    .accessibilityElement(children: .combine)
                    .accessibilityValue(place == model.steps.count - 1 ? "Now" : "Done")
                    .transition(.rise(reduceMotion))
                }
            }
            .onChange(of: model.steps.last) { _, step in if let step { AccessibilityNotification.Announcement(step).post() } }
        }
    }

    // MARK: - The plan

    @ViewBuilder private func plan(_ goal: Goal, _ reading: PlanReading) -> some View {
        if reading.stage == .blocked, let check = goal.planCheck {
            WorkSection("What’s in the way") {
                VStack(alignment: .leading, spacing: Space.item) {
                    ForEach(Array(check.problems.enumerated()), id: \.offset) { _, problem in
                        HStack(alignment: .top, spacing: Space.item) {
                            LineGlyph(.stop, .body).foregroundStyle(Tone.failed.colour)
                            Text(problem).type(.body).foregroundStyle(Palette.prose)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
            }
        } else if let dropped = reading.dropped {
            WorkSection("Why it isn’t running") { Text(dropped).type(.body).foregroundStyle(Palette.prose) }
        }
        if let outcome = goal.outcome?.trimmed, !outcome.isEmpty {
            WorkSection("Done when") { Text(outcome).type(.body).foregroundStyle(Palette.prose) }
        }
        waves(goal.waves)
        if let words = model.plan?.value?.words {
            WorkSection("Your words") { Text(words).type(.body).foregroundStyle(Palette.prose) }
        }
    }

    @ViewBuilder private func waves(_ waves: [GoalRest.Wave]) -> some View {
        let isWide = isLow && !isLargest && waves.count > 1
        if isWide {
            HStack(alignment: .top, spacing: Space.section) {
                ForEach(0..<2, id: \.self) { side in
                    VStack(alignment: .leading, spacing: Space.group) {
                        ForEach(waves.enumerated().filter { $0.offset % 2 == side }.map(\.element)) { PlanWave(wave: $0, model: model) }
                    }
                    .frame(maxWidth: .infinity)
                }
            }
        } else {
            ForEach(waves) { PlanWave(wave: $0, model: model) }
        }
        let loose = model.tasks(outside: waves)
        if !loose.isEmpty { PlanTasks(title: "Tasks", tasks: loose, mac: model.mac) }
        if let tasks = model.tasks, tasks.hasMore {
            SkeletonLines(widths: [0.8]).task(id: tasks.rows.count) { await tasks.more() }
        }
    }

    // MARK: - What to do with it

    @ViewBuilder private func actions(_ reading: PlanReading) -> some View {
        let isOff = model.mac.isGone
        if let ref = model.goal?.value?.ref, [.running, .past, .blocked].contains(reading.stage) {
            Button("Open the goal") { frame.open(WorkPlace(model.mac, .goal(ref))) }.buttonStyle(.quiet)
                .frame(maxWidth: Size.bar)
                .frame(maxWidth: .infinity, alignment: isLow ? .trailing : .center)
        }
        // A drop whose answer was lost is asked again, though the goal may be gone.
        if model.failure != nil || !model.isUnread && (isOff || !reading.buttons.isEmpty || model.hint != nil) {
            if isOff {
                MacNotice(mac: model.mac)
            } else if let failure = model.failure {
                Notice(failure.words, tone: .failed, icon: .stop) {
                    Button(failure.again) { Task { await model.act(failure.act) } }.disabled(model.busy != nil)
                }
                .buttonStyle(.words)
                .accessibilityElement(children: .contain)
            } else if let hint = model.hint {
                Notice(hint, tone: .idle, icon: .gauge) {
                    Button("Run it anyway") { Task { await model.act(.run(.init(now: true, pastLimit: true))) } }.disabled(model.busy != nil)
                }
                .buttonStyle(.words)
                .accessibilityElement(children: .contain)
            } else if let limit = reading.limit {
                Notice(limit.words, tone: .idle, icon: .gauge)
            }
            if !model.isUnread, !reading.buttons.isEmpty {
                ButtonRow {
                    ForEach(reading.buttons, id: \.label) { button in
                        Button { Task { await model.act(button.act) } } label: { IconLabel(button.label, button.needsFace ? .face : nil) }
                            .buttonStyle(button.isMain ? .main : .quiet)
                            .disabled((isOff && button.act != .changeWords) || model.busy != nil)
                    }
                }
                .frame(maxWidth: Size.bar)
                .frame(maxWidth: .infinity, alignment: isLow ? .trailing : .center)
            }
        }
    }
}

/// Turning the plan down.
private struct PlanMore: View {
    let model: PlanModel
    let acts: [PlanAct]
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        SheetFrame(model.goal?.value?.name ?? "Plan") {
            Group {
                if acts.contains(.replan) { Choice(icon: .again, title: "Change the words and plan again") { act(.replan) } }
                if acts.contains(.dropGoal) { Choice(icon: .bin, title: "Drop the goal", isGrave: true) { act(.dropGoal) } }
            }
            .disabled(model.mac.isGone || model.busy != nil)
        }
    }

    private func act(_ act: PlanAct) {
        dismiss()
        Task { await model.act(act) }
    }
}

/// One step of the goal: its tasks, and whether the goal stops after it.
private struct PlanWave: View {
    let wave: GoalRest.Wave
    let model: PlanModel

    var body: some View {
        PlanTasks(title: "\(wave.wave). \(wave.name ?? "")".trimmed, tasks: model.tasks(in: wave.wave), mac: model.mac, stopsAfter: wave.stopAfter)
    }
}

private struct PlanTasks: View {
    let title: String
    let tasks: [TaskRow]
    let mac: MacStore
    var stopsAfter = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isWhole = false

    var body: some View {
        let isLong = tasks.count > 5
        WorkSection(title) {
            ForEach(isLong && !isWhole ? Array(tasks.prefix(3)) : tasks) { task in
                OpeningRow(title: task.title) {
                    TaskPip(tone: task.pip)
                } more: {
                    TaskWords(ref: task.ref, mac: mac).padding(.leading, 20 + Space.item)
                }
                .accessibilityValue(task.pip == .plain ? "" : task.pip == .done ? "Done" : task.pip == .failed ? "Failed" : task.pip == .needs ? "Needs you" : "Running")
            }
            if isLong, !isWhole {
                Button("Show all \(tasks.count)") { withAnimation(.move.still(reduceMotion)) { isWhole = true } }
                    .buttonStyle(.words)
                    .padding(.leading, -Space.related)
            }
            if stopsAfter {
                HStack(alignment: .top, spacing: Space.item) {
                    LineGlyph(.flag, .strong).frame(width: 20)
                    Text("Stops here for your review").type(.strong)
                }
                .foregroundStyle(Tone.goal.colour)
                .padding(.top, Space.item)
                .accessibilityElement(children: .combine)
            }
        }
    }
}

/// What a task is about, read when its row is opened.
private struct TaskWords: View {
    let ref: String
    let mac: MacStore
    @State private var page: Page<BoardTask>?

    var body: some View {
        Group {
            if let task = page?.value {
                Text(task.detail?.trimmed ?? "").type(.meta).foregroundStyle(Palette.faint)
            } else if page?.trouble != nil || mac.isGone {
                Text("Can’t be read right now.").type(.meta).foregroundStyle(Palette.faint)
            } else {
                SkeletonLines(widths: [0.7])
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onAppear { if page == nil { page = mac.task(ref) } }
    }
}

/// How far a task is, as a piece of its goal's line. Outlined until it starts.
struct TaskPip: View {
    let tone: Tone

    var body: some View {
        Group {
            if tone == .plain { Rectangle().strokeBorder(Palette.outline, lineWidth: 1.5) } else { tone.colour }
        }
        .frame(width: 20, height: 6)
        .alignmentGuide(.firstTextBaseline) { $0[.bottom] + 3 }
        .accessibilityHidden(true)
    }
}

private extension TaskRow {
    var pip: Tone {
        if failed || lost { return .failed }
        return switch status {
        case .done: .done
        case .working: .working
        case .needs: .needs
        default: starting ? .working : .plain
        }
    }
}
