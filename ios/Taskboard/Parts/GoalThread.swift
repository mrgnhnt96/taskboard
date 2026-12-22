import SwiftUI

/// A goal as a line of its tasks: one segment each, and the one that matters now is taller.
struct GoalThread: View {
    enum Segment: Equatable { case done, running, current, waiting }

    let segments: [Segment]
    let tone: Tone
    var height: CGFloat = 14
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        let isMany = segments.count > 24
        Shares(gap: isMany ? 1 : 2) {
            ForEach(segments.indices, id: \.self) { place in
                let segment = segments[place]
                SegmentView(segment: segment, tone: tone)
                    .frame(height: segment == .current ? height : segment == .running ? 8 : 4)
                    .layoutValue(key: Share.self, value: segment == .current ? (isMany ? 4 : 2) : 1)
            }
        }
        .frame(height: height)
        .animation(.move.still(reduceMotion), value: segments)
        // Its row or header says how far the goal is.
        .accessibilityHidden(true)
    }
}

extension GoalThread {
    init(_ goal: GoalRow, tone: Tone) {
        self.init(segments: Self.segments(of: goal), tone: tone, height: 12)
    }

    /// The counts may overlap: what's furthest along is drawn first, and there are never more than there are tasks.
    static func segments(of goal: GoalRow) -> [Segment] {
        let parts: [(Segment, Int)] = [(.done, goal.done), (.running, goal.active), (.current, goal.needs + goal.failed), (.waiting, goal.total)]
        return Array(parts.flatMap { Array(repeating: $0, count: min(max($1, 0), goal.total)) }.prefix(max(goal.total, 0)))
    }
}

private struct SegmentView: View {
    let segment: GoalThread.Segment
    let tone: Tone
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var hasStarted = false

    var body: some View {
        switch segment {
        case .waiting: Rectangle().strokeBorder(Palette.outline)
        case .done: Tone.done.colour
        case .current: tone.colour
        case .running:
            Tone.working.colour.overlay {
                if !reduceMotion {
                    GeometryReader { space in
                        Palette.raised.opacity(0.55)
                            .frame(width: space.size.width * 0.4)
                            .offset(x: space.size.width * (hasStarted ? 1 : -0.4))
                            .animation(.linear(duration: 1.6).repeatForever(autoreverses: false), value: hasStarted)
                    }
                    .onAppear { hasStarted = true }
                }
            }
            .clipped()
        }
    }
}

private struct Share: LayoutValueKey { static let defaultValue: CGFloat = 1 }

/// Side by side on one baseline, each as wide as its share.
private struct Shares: Layout {
    let gap: CGFloat

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let height = subviews.map { $0.sizeThatFits(.unspecified).height }.max() ?? 0
        return CGSize(width: proposal.width ?? 0, height: proposal.height ?? height)
    }

    func placeSubviews(in bounds: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        let shares = subviews.map { $0[Share.self] }, total = shares.reduce(0, +)
        guard total > 0 else { return }
        let room = max(0, bounds.width - gap * CGFloat(subviews.count - 1))
        var x = bounds.minX
        for (view, share) in zip(subviews, shares) {
            let width = room * share / total
            view.place(at: CGPoint(x: x, y: bounds.maxY), anchor: .bottomLeading, proposal: .init(width: width, height: nil))
            x += width + gap
        }
    }
}
