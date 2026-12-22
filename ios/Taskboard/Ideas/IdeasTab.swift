import SwiftUI

/// Every idea from the shown Macs, by what it waits for.
struct IdeasTab: View {
    @Environment(Frame.self) private var frame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var reported = Self.ideas(.reported)
    @State private var researching = Self.ideas(.digging)
    @State private var new = Self.ideas(.new)
    @State private var planned = Self.ideas(.planned)
    @State private var shelved = Self.ideas(.shelved)
    /// Goals nothing has been run of. An idea that became one of them has a plan to read.
    @State private var ready = Together<GoalRow>({ $0.goals(.ready) }) { $0.updatedAt > $1.updatedAt }
    @State private var opened: Set<IdeaRow.State> = []

    private typealias Ideas = Together<IdeaRow>

    var body: some View {
        let groups = IdeaGroups(
            reported: reported.rows, researching: researching.rows, new: new.rows, planned: planned.rows,
            readyGoals: Set(ready.rows.map(\.id))
        )
        let all = [reported, researching, new, planned, shelved]
        TabPage(.ideas, refresh: refresh) {
            UnreadMacs(all.flatMap(\.unreadable), retry: refresh)
            if all.allSatisfy(\.rows.isEmpty) {
                if all.contains(where: \.isLoading) {
                    SkeletonRows()
                } else if all.contains(where: \.isUnknown) {
                    QuietBlock(title: "Nothing read yet")
                } else {
                    QuietBlock(title: "No ideas yet")
                    Button("Write one down") { frame.write(.idea) }.buttonStyle(.quiet).padding(.horizontal, Space.gutter)
                }
                BacklogLine()
            } else {
                group("Ready to decide", groups.toDecide, more: [reported])
                group("With Claude", groups.withClaude, more: [researching])
                group("Not looked into", groups.new, more: [new])
                VStack(spacing: 0) {}.frame(height: Space.group)
                BacklogLine()
                putBy("Planned", .goals, .planned, groups.planned, count: planned.total - (planned.rows.count - groups.planned.count), planned)
                putBy("Shelved", .clock, .shelved, shelved.rows, count: shelved.total, shelved)
            }
        }
        .following(reported)
        .following(researching)
        .following(new)
        .following(planned)
        .following(shelved)
        .following(ready)
    }

    private static func ideas(_ state: IdeaRow.State) -> Ideas {
        // As the board lists them: those with a question first, then the last changed.
        Ideas({ $0.ideas(state: state) }) {
            let (one, other) = ($0.questions > 0, $1.questions > 0)
            return one == other ? $0.updatedAt > $1.updatedAt : one
        }
    }

    private func refresh() async {
        for one in [reported, researching, new, planned, shelved] { await one.refresh() }
        await ready.refresh()
    }

    private func place(_ one: Ideas.Placed) -> IdeaPlace { IdeaPlace(mac: one.mac.id, ref: one.item.ref) }

    @ViewBuilder private func group(_ title: String, _ rows: [Ideas.Placed], more: [Ideas]) -> some View {
        if !rows.isEmpty {
            GroupHeading(title: title)
            ForEach(rows) { one in
                let isPlanReady = one.item.state == .planned
                let look = one.item.look(isPlanReady: isPlanReady, hasDraft: frame.drafts.hasAnswer(to: place(one)))
                Button { frame.open(place(one), in: .ideas) } label: {
                    ItemRow(
                        look.icon, look.tone, title: one.item.title,
                        about: .about(look.word, look.tone, one.item.project, frame.name(of: one.mac)), leads: true
                    )
                }
                .buttonStyle(.wholeRow)
            }
        }
        ForEach(more.indices, id: \.self) { rest(of: more[$0]) }
    }

    @ViewBuilder private func rest(of list: Ideas) -> some View {
        if list.hasMore { SkeletonRows(count: 2).onAppear { Task { await list.more() } }.id(list.rows.count) }
    }

    /// Ideas that wait for nothing, behind a row that opens.
    @ViewBuilder private func putBy(
        _ title: String, _ icon: Icon, _ state: IdeaRow.State, _ rows: [Ideas.Placed], count: Int, _ list: Ideas
    ) -> some View {
        let isOpen = opened.contains(state)
        if !rows.isEmpty {
            Button {
                withAnimation(.move.still(reduceMotion)) { opened.formSymmetricDifference([state]) }
            } label: {
                HStack(spacing: Space.item) {
                    Glyph(icon).foregroundStyle(Palette.faint)
                    Text(title).type(.body).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
                    Text(count, format: .number).type(.meta).foregroundStyle(Palette.faint)
                    Glyph(.go, 16).foregroundStyle(Palette.faint).rotationEffect(.degrees(isOpen ? 90 : 0))
                }
                .padding(.horizontal, Space.gutter)
                .frame(minHeight: Size.button)
            }
            .buttonStyle(.wholeRow)
            .accessibilityHint(isOpen ? "Hides them" : "Shows them")
            if isOpen {
                ForEach(rows) { one in
                    Button { frame.open(place(one), in: .ideas) } label: {
                        HStack(spacing: Space.item) {
                            VStack(alignment: .leading, spacing: 0) {
                                Text(one.item.title).type(.strong).foregroundStyle(Palette.text)
                                Text.about(nil, .plain, one.item.project, frame.name(of: one.mac)).type(.meta).foregroundStyle(Palette.faint)
                            }
                            .multilineTextAlignment(.leading)
                            .frame(maxWidth: .infinity, alignment: .leading)
                            Glyph(.go, 16).foregroundStyle(Palette.faint)
                        }
                        .padding(.vertical, Space.related)
                        .padding(.leading, Space.gutter + Size.icon + Space.item)
                        .padding(.trailing, Space.gutter)
                        .frame(minHeight: Size.button)
                    }
                    .buttonStyle(.wholeRow)
                    .transition(.rise(reduceMotion))
                }
                rest(of: list)
            }
        }
    }
}

/// Which group each idea is in.
struct IdeaGroups {
    typealias Placed = Together<IdeaRow>.Placed

    /// Most questions first, then the last changed.
    let toDecide: [Placed]
    let withClaude: [Placed]
    let new: [Placed]
    /// The ones whose goal has been run.
    let planned: [Placed]

    /// `readyGoals` as a list of goals from several Macs names them.
    init(reported: [Placed], researching: [Placed], new: [Placed], planned: [Placed], readyGoals: Set<String>) {
        func isReady(_ one: Placed) -> Bool { one.item.goal.map { readyGoals.contains("\(one.mac.id) \($0)") } ?? false }
        func byChange(_ one: Placed, _ other: Placed) -> Bool { one.item.updatedAt > other.item.updatedAt }
        toDecide = (reported.filter { !$0.item.planning } + planned.filter(isReady)).sorted {
            $0.item.questions == $1.item.questions ? byChange($0, $1) : $0.item.questions > $1.item.questions
        }
        withClaude = (researching + (reported + new).filter(\.item.planning)).sorted(by: byChange)
        self.new = new.filter { !$0.item.planning }
        self.planned = planned.filter { !isReady($0) }
    }
}
