import SwiftUI

/// The questions Taskboard answered for the owner, and why. Any of them can be asked after all.
struct HandledPage: View {
    @Environment(Frame.self) private var frame
    @AccessibilityFocusState private var isOnTitle: Bool

    var body: some View {
        let list = frame.desk.handled, rows = list.rows
        NeedsPage(title: "Handled for you", tone: .plain) {
            Text("Handled for you").type(.headline).foregroundStyle(Palette.text)
                .padding(.horizontal, Space.gutter)
                .padding(.top, Space.related)
                .padding(.bottom, Space.gutter)
                .accessibilityAddTraits(.isHeader)
                .accessibilityFocused($isOnTitle)
            LazyVStack(alignment: .leading, spacing: 0) {
                UnreadMacs(list.unreadable, retry: list.refresh)
                if !rows.isEmpty {
                    ForEach(rows) { HandledRow(entry: $0) }
                    if list.hasMore { SkeletonRows(count: 2).onAppear { Task { await list.more() } }.id(rows.count) }
                } else if list.isLoading {
                    SkeletonRows(count: 4)
                } else {
                    QuietBlock(title: list.isUnknown ? "Nothing read yet" : "Every question came to you today")
                }
            }
            .padding(.bottom, Space.section)
        }
        .refreshable { await list.refresh() }
        .onAppear { isOnTitle = true }
    }
}

private struct HandledRow: View {
    let entry: HandledList.Entry
    @Environment(Frame.self) private var frame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let item = entry.item, question = item.title ?? item.text, tone: Tone = entry.isPulled ? .needs : .done
        VStack(alignment: .leading, spacing: Space.related) {
            VStack(alignment: .leading, spacing: 0) {
                Text(question).type(.strong).foregroundStyle(Palette.text)
                Text.about(nil, .plain, Lost.time(item.at, now: .now), item.project, frame.name(of: entry.mac)).type(.meta).foregroundStyle(Palette.faint)
            }
            HStack(alignment: .top, spacing: Space.item) {
                LineGlyph(entry.isPulled ? .again : .tick, .strong).foregroundStyle(tone.colour)
                VStack(alignment: .leading, spacing: 0) {
                    Text(entry.isPulled ? "Asked again, now in Needs me" : item.text).type(.strong).foregroundStyle(Palette.text)
                    if !entry.isPulled, let why = item.why { Text(why).type(.meta).foregroundStyle(Palette.faint) }
                }
            }
            if item.canPull, !entry.isPulled {
                Button("Pull back") { Task { await entry.pullBack() } }.buttonStyle(.small)
                    .disabled(entry.mac.isGone || entry.deed.doing != nil)
                    .accessibilityLabel("Pull back the answer to: \(question)")
            }
            DeedNotice(deed: entry.deed, isOff: entry.mac.isGone)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.gutter)
        .padding(.vertical, Space.item)
        .animation(.move.still(reduceMotion), value: entry.isPulled)
        .animation(.move.still(reduceMotion), value: entry.deed.failure)
    }
}
