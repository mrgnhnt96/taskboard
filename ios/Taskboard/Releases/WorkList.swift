import Observation
import SwiftUI

/// What went into a release, or will go into the next one, with the names of the goals it was for.
@MainActor @Observable
final class ReleaseContents {
    struct Group: Equatable, Identifiable {
        /// Nil for work that has no goal.
        var goal: String?
        var work: [ReleaseWork]
        var id: String { goal ?? "" }
    }

    static let few = 4
    let list: Listing<ReleaseWork>
    private(set) var isAll = false
    private var goals: [String: Page<Goal>] = [:]
    @ObservationIgnored private let store: MacStore

    /// `ref` is a release's, or `unreleased`.
    init(_ ref: String, project: String, on store: MacStore) {
        self.store = store
        list = store.work(in: ref, project: project)
    }

    var groups: [Group] { Self.groups(list.rows, first: isAll ? nil : Self.few) }

    /// By goal in the order they came, and what has none at the end.
    static func groups(_ rows: [ReleaseWork], first count: Int? = nil) -> [Group] {
        var groups: [Group] = []
        for row in rows {
            if let place = groups.firstIndex(where: { $0.goal == row.goal }) { groups[place].work.append(row) } else { groups.append(.init(goal: row.goal, work: [row])) }
        }
        groups = groups.filter { $0.goal != nil } + groups.filter { $0.goal == nil }
        guard var left = count else { return groups }
        return groups.compactMap { group in
            let work = Array(group.work.prefix(left))
            left -= work.count
            return work.isEmpty ? nil : Group(goal: group.goal, work: work)
        }
    }

    func title(of group: Group) -> String { group.goal.map { goals[$0]?.value?.row.name ?? "…" } ?? "On their own" }

    /// Reads the names of the goals on the screen.
    func name(_ groups: [Group]) {
        for goal in groups.compactMap(\.goal) where goals[goal] == nil { goals[goal] = store.goal(goal) }
    }

    func showAll() async {
        isAll = true
        var count = -1
        while list.hasMore, list.rows.count > count {
            count = list.rows.count
            await list.more()
        }
    }
}

/// The work itself. In a lazy stack, so a long list only makes what's on the screen.
struct WorkList: View {
    let contents: ReleaseContents

    private struct Named: Equatable {
        let contents: ObjectIdentifier
        let goals: [String?]
    }

    var body: some View {
        let groups = contents.groups
        ForEach(groups) { group in
            Text(contents.title(of: group)).type(.metaStrong).foregroundStyle(Palette.faint)
                .padding(.horizontal, Space.gutter)
                .padding(.top, group == groups.first ? Space.inside : Space.gutter)
                .accessibilityAddTraits(.isHeader)
            ForEach(group.work) { work in
                Text(work.title).type(.body).foregroundStyle(Palette.prose)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Space.gutter)
                    .padding(.vertical, Space.inside)
            }
        }
        // A release that's done has contents of its own, for the same goals.
        .onChange(of: Named(contents: ObjectIdentifier(contents), goals: groups.map(\.goal)), initial: true) { contents.name(groups) }
        if !contents.isAll, contents.list.total > ReleaseContents.few {
            Button("Show all \(contents.list.total)") { Task { await contents.showAll() } }
                .buttonStyle(.words)
                .padding(.horizontal, Space.related)
        }
    }
}
