import SwiftUI

extension Path {
    /// Reads an SVG path. It knows the commands the icons use: M, L, H, V, C, S, A and Z, each also relative. Nil when
    /// there's anything else in it.
    init?(svg text: String) {
        var words = PathWords(text), path = Path(), at = CGPoint.zero, start = CGPoint.zero
        /// The last curve's second control point, which `S` mirrors.
        var bend: CGPoint?
        var command: Character?

        while !words.isAtEnd {
            if let next = words.command() { command = next } else if command == nil { return nil }
            guard let now = command else { return nil }
            let from = now.isLowercase ? at : .zero
            func point() -> CGPoint? {
                guard let x = words.number(), let y = words.number() else { return nil }
                return CGPoint(x: from.x + x, y: from.y + y)
            }
            var newBend: CGPoint?

            switch now.uppercased() {
            case "M":
                guard let to = point() else { return nil }
                path.move(to: to)
                (at, start) = (to, to)
                // More points after a move are lines.
                command = now == "m" ? "l" : "L"
            case "L":
                guard let to = point() else { return nil }
                path.addLine(to: to)
                at = to
            case "H":
                guard let x = words.number() else { return nil }
                at.x = from.x + x
                path.addLine(to: at)
            case "V":
                guard let y = words.number() else { return nil }
                at.y = from.y + y
                path.addLine(to: at)
            case "C", "S":
                let first = now.uppercased() == "C" ? point() : CGPoint(x: 2 * at.x - (bend ?? at).x, y: 2 * at.y - (bend ?? at).y)
                guard let first, let second = point(), let to = point() else { return nil }
                path.addCurve(to: to, control1: first, control2: second)
                (at, newBend) = (to, second)
            case "A":
                guard let rx = words.number(), let ry = words.number(), rx == ry, rx > 0, words.number() != nil, let large = words.flag(),
                      let sweep = words.flag(), let to = point()
                else { return nil }
                path.addArc(from: at, to: to, radius: rx, large: large, sweep: sweep)
                at = to
            case "Z":
                path.closeSubpath()
                at = start
                command = nil
            default: return nil
            }
            bend = newBend
        }
        self = path
    }

    /// Part of a circle, given the way SVG gives it: by its ends.
    private mutating func addArc(from: CGPoint, to: CGPoint, radius: CGFloat, large: Bool, sweep: Bool) {
        let half = CGPoint(x: (to.x - from.x) / 2, y: (to.y - from.y) / 2), reach = hypot(half.x, half.y)
        guard reach > 0 else { return }
        // Ends further apart than the circle is wide make it bigger.
        let radius = max(radius, reach)
        let away = (radius * radius - reach * reach).squareRoot() / reach * (large == sweep ? -1 : 1)
        let centre = CGPoint(x: from.x + half.x - half.y * away, y: from.y + half.y + half.x * away)
        addArc(
            center: centre, radius: radius, startAngle: .radians(atan2(from.y - centre.y, from.x - centre.x)),
            endAngle: .radians(atan2(to.y - centre.y, to.x - centre.x)), clockwise: !sweep
        )
    }
}

/// The commands and numbers of an SVG path, which may stand against each other: `M10-3.5.2`.
private struct PathWords {
    private var rest: Substring

    init(_ text: String) { rest = text[...] }

    var isAtEnd: Bool {
        mutating get {
            rest = rest.drop { $0 == " " || $0 == "," }
            return rest.isEmpty
        }
    }

    mutating func command() -> Character? {
        guard !isAtEnd, let first = rest.first, first.isLetter else { return nil }
        return rest.removeFirst()
    }

    mutating func number() -> CGFloat? {
        guard !isAtEnd else { return nil }
        var end = rest.startIndex, hasPoint = false
        while end < rest.endIndex {
            switch rest[end] {
            case "-" where end == rest.startIndex: break
            case "." where !hasPoint: hasPoint = true
            case "0"..."9": break
            default:
                defer { rest = rest[end...] }
                return Double(rest[..<end]).map { CGFloat($0) }
            }
            end = rest.index(after: end)
        }
        defer { rest = rest[end...] }
        return Double(rest).map { CGFloat($0) }
    }

    /// An arc's flags are one digit each, and need nothing between them.
    mutating func flag() -> Bool? {
        guard !isAtEnd, let first = rest.first, first == "0" || first == "1" else { return nil }
        rest.removeFirst()
        return first == "1"
    }
}
