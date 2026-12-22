import SwiftUI

/// A goal's tasks in the waves they run in. What's done is folded away.
struct GoalTasks: View {
    let mac: MacStore
    let goal: Goal
    let tasks: Listing<TaskRow>
    let clock: MacClock
    @Binding var open: [Int: Bool]
    @Binding var showsDone: Bool
    let pickWave: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let waves = goal.rest.waves, current = Self.current(waves), hidden = showsDone ? 0 : Self.folded(waves)
        if goal.state == .ready, let check = goal.rest.planCheck, !check.problems.isEmpty {
            VStack(alignment: .leading, spacing: Space.related) {
                ForEach(check.problems, id: \.self) { Notice($0, tone: .needs, icon: .warn) }
            }
            .banner(on: .plain)
            .padding(.horizontal, Space.gutter).padding(.top, Space.gutter)
            .accessibilityIdentifier("goal.tasks.check")
        }
        if waves.count > 4, let current {
            Button(action: pickWave) {
                HStack(spacing: Space.inside) {
                    Text(Self.place(current, waves))
                    Glyph(.down, 16)
                }
            }
            .buttonStyle(.words).padding(.leading, Space.related).padding(.top, Space.related)
            .accessibilityIdentifier("goal.tasks.pick")
        }
        if goal.total == 0 {
            QuietBlock(title: "No tasks planned yet")
        } else if waves.count < 2 {
            rows(tasks.rows, current: nil)
            more
        } else {
            if hidden > 0 {
                Button { withAnimation(.move.still(reduceMotion)) { showsDone = true } } label: {
                    WaveHeading(title: "Waves 1 to \(hidden)", count: GoalStanding.tasks(waves.prefix(hidden).reduce(0) { $0 + $1.total }), isDone: true, isOpen: false)
                }
                .buttonStyle(.plain)
                .accessibilityIdentifier("goal.tasks.finished")
            }
            ForEach(waves.dropFirst(hidden), id: \.wave) { wave in
                let mine = tasks.rows.filter { $0.wave == wave.wave }, isOpen = open[wave.wave] ?? Self.isOpen(wave, mine)
                Section {
                    if isOpen {
                        rows(mine, current: current)
                        if mine.count < wave.total { more }
                    }
                    if wave.stopAfter, wave.state != "done" {
                        Label { Text("Stops here for your review").type(.meta) } icon: { Glyph(.flag, 20) }
                            .foregroundStyle(Tone.goal.onTint).padding(.horizontal, Space.gutter).padding(.vertical, Space.item)
                    }
                } header: {
                    Button { withAnimation(.move.still(reduceMotion)) { open[wave.wave] = !isOpen } } label: {
                        WaveHeading(title: Self.title(wave), count: Self.count(wave), isDone: wave.done >= wave.total, isOpen: isOpen)
                    }
                    .buttonStyle(.plain)
                    .accessibilityHint(isOpen ? "Hides its tasks" : "Shows its tasks")
                    .accessibilityIdentifier("goal.tasks.wave-\(wave.wave)")
                    .id(wave.wave)
                }
            }
            // Tasks nobody put in a wave.
            rows(tasks.rows.filter { task in !waves.contains { $0.wave == task.wave } }, current: nil)
            more
        }
    }

    private func rows(_ some: [TaskRow], current: Int?) -> some View {
        ForEach(some) { task in
            WorkLink(mac, .task(task.ref)) { TaskLine(task: task, isAfter: Self.isAfter(task, current), clock: clock) }
        }
    }

    @ViewBuilder private var more: some View {
        if tasks.hasMore || !tasks.isLoaded { SkeletonRows(count: 2).task(id: tasks.rows.count) { await tasks.more() } }
    }

    // MARK: - Waves

    /// The wave that's on: the first with work left.
    static func current(_ waves: [GoalRest.Wave]) -> Int? { waves.first { $0.done < $0.total }?.wave }
    static func isAfter(_ task: TaskRow, _ current: Int?) -> Bool { current.flatMap { on in task.wave.map { $0 > on } } ?? false }

    static func place(_ current: Int, _ waves: [GoalRest.Wave]) -> String { "Wave \((waves.firstIndex { $0.wave == current } ?? 0) + 1) of \(waves.count)" }

    /// How many waves at the front go in one line. Two fit as they are.
    static func folded(_ waves: [GoalRest.Wave]) -> Int {
        let done = waves.prefix { $0.done >= $0.total }.count
        return done > 2 && done < waves.count ? done : 0
    }

    static func isOpen(_ wave: GoalRest.Wave, _ tasks: [TaskRow]) -> Bool {
        wave.done < wave.total && (wave.total <= 20 || tasks.contains { TaskStanding($0).isLive || $0.failed })
    }

    static func title(_ wave: GoalRest.Wave) -> String { "Wave \(wave.wave)" + (wave.name.map { $0.isEmpty ? "" : " · \($0)" } ?? "") }

    static func count(_ wave: GoalRest.Wave) -> String {
        wave.done == 0 || wave.done >= wave.total ? GoalStanding.tasks(wave.total) : "\(wave.done) of \(wave.total)"
    }
}

private struct WaveHeading: View {
    let title: String
    let count: String
    let isDone: Bool
    let isOpen: Bool

    var body: some View {
        HStack(spacing: Space.related) {
            if isDone { Glyph(.tick, 20).foregroundStyle(Tone.done.colour) }
            Text(title).type(.bold).foregroundStyle(Palette.text).multilineTextAlignment(.leading)
            Spacer(minLength: Space.related)
            Text(count).type(.meta).foregroundStyle(Palette.faint).fixedSize()
            Glyph(.go, 16).foregroundStyle(Palette.faint).rotationEffect(.degrees(isOpen ? 90 : 0))
        }
        .padding(.horizontal, Space.gutter)
        .frame(maxWidth: .infinity, minHeight: Size.button)
        .background(Palette.surface)
        .contentShape(.rect)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// A task in a goal, in a search or beside another task.
struct TaskLine: View {
    let task: TaskRow
    var isAfter = false
    let clock: MacClock

    var body: some View {
        let standing = TaskStanding(task, isAfter: isAfter), look = standing.look(task, clock)
        ItemRow(look.icon, look.tone, title: task.title, about: .about(look.word, look.tone, standing.line(task)), leads: true)
            .lineLimit(3)
    }
}

/// Which wave to go to, in a goal with many.
struct WaveSheet: View {
    let waves: [GoalRest.Wave]
    let go: (Int) -> Void

    var body: some View {
        let current = GoalTasks.current(waves)
        SheetFrame("Go to a wave") {
            ForEach(waves, id: \.wave) { wave in
                Choice(
                    icon: wave.done >= wave.total ? .tick : wave.wave == current ? .work : .ring, title: GoalTasks.title(wave),
                    about: GoalTasks.count(wave), isChosen: wave.wave == current
                ) { go(wave.wave) }
            }
        }
    }
}
