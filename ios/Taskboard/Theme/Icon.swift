import SwiftUI

/// The design's own icons, as SVG paths in a 24 by 24 square.
enum Icon: String, CaseIterable {
    // What something is.
    case question = "M4 5h16v11H11l-4 4v-4H4zM10 9a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6.9M12 13.6v.1"
    case stop = "M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16v.1"
    case closed = "M3 5h18v14H3zM7 9l3 3-3 3M14 9.5l4 5M18 9.5l-4 5"
    case flag = "M6 21V4h12l-3 4 3 4H6"
    case design = "M4 4h16v16H4zM4 9h16M10 9v11"
    case todo = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 12.2l2.4 2.4 4.6-5"
    case clock = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2"
    case task = "M5 5h14v14H5zM9 12h6"
    case backlog = "M5 6h14M5 12h14M5 18h8"
    case wait = "M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM5 20c.8-3.4 3.5-5 7-5s6.2 1.6 7 5"
    case shield = "M12 3l8 3v6c0 4.5-3.2 7.6-8 9-4.8-1.4-8-4.5-8-9V6z"
    case work = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 8.5l5.5 3.5-5.5 3.5z"
    case pause = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 9v6M14 9v6"
    case ring = "M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z"
    case hour = "M7 3h10M7 21h10M8 3c0 5 8 6 8 9s-8 4-8 9M16 3c0 5-8 6-8 9s8 4 8 9"
    case pr = "M7 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7 8v12M17 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17 16V9a3 3 0 0 0-3-3h-3"
    case doc = "M6 3h8l4 4v14H6zM9 11h6M9 15h6"
    case warn = "M12 4l9 16H3zM12 10v4.5M12 17v.1"
    // What a backlog item is.
    case bug = "M8 9h8v6a4 4 0 0 1-8 0zM9.5 9a2.5 2.5 0 0 1 5 0M4 8l4 2M20 8l-4 2M3.5 13.5H8M16 13.5h4.5M5 19l3.5-2M19 19l-3.5-2"
    case gap = "M4 6h6v12H4M20 6h-6v12h6"
    case follow = "M5 5v7a3 3 0 0 0 3 3h11M15 11l4 4-4 4"
    case clean = "M14 4l-3 8M8 12h7l2 8H5zM10 16v4M13.5 16v4"
    // The tabs.
    case needs = "M4 5h16v14H4zM4 13h5l1.5 2.5h3L15 13h5"
    case goals = "M3 17h4M10 17h4M10 13h4M17 17h4"
    case ideas = "M9 18h6M10 21h4M12 3a6 6 0 0 0-3.6 10.8c.6.5.9 1.2.9 2h5.4c0-.8.3-1.5.9-2A6 6 0 0 0 12 3z"
    case releases = "M4 4h8l8 8-8 8-8-8zM8 8v.1"
    // Connecting.
    case mac = "M5 5h14v10H5zM2.5 19h19"
    case phone = "M7 3h10v18H7zM11 18h2"
    case wifi = "M3 9.5c5-4.6 13-4.6 18 0M6.5 13c3-2.8 8-2.8 11 0M10 16.5c1.2-1 2.8-1 4 0M12 19.5v.01"
    case away = "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M3 12h18M12 3c3.5 3 3.5 15 0 18M12 3c-3.5 3-3.5 15 0 18"
    case off = "M4 4l16 16M8.5 15.5a5 5 0 0 1 5-1.3M5 12a10 10 0 0 1 5-2.7M14 9.2A10 10 0 0 1 19 12M12 19v.1"
    case face = "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 9.5v1M15 9.5v1M12 9.5v3h-1M9.3 15.2c1.6 1.2 3.8 1.2 5.4 0"
    // Doing.
    case back = "M15 5l-7 7 7 7"
    case go = "M9 5l7 7-7 7"
    case down = "M6 9l6 6 6-6"
    case plus = "M12 5v14M5 12h14"
    case more = "M5.5 12h.1M12 12h.1M18.5 12h.1"
    case tick = "M5 12.5l4.5 4.5L19 7.5"
    case no = "M6 6l12 12M18 6L6 18"
    case gauge = "M4 18a9 9 0 1 1 16 0M12 14l4-5"
    case open = "M9 5H5v14h14v-4M13 5h6v6M19 5l-9 9"
    case again = "M20 12a8 8 0 1 1-2.5-5.8M20 4v4h-4"
    // Writing and reading what's new.
    case mic = "M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3"
    case folder = "M3 6h6.5l2 2.5H21V19H3z"
    case search = "M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.2 16.2L21 21"
    case bin = "M5 7h14M10 4h4M7 7l1 13h8l1-13"
    case add = "M5 5h14v14H5zM12 8.5v7M8.5 12h7"
    case minus = "M6 12h12"

    fileprivate var stroke: CGFloat { self == .more ? 3 : 2 }
    @MainActor fileprivate var path: Path { Self.paths[self] ?? Path() }
    @MainActor private static let paths = Dictionary(uniqueKeysWithValues: allCases.map { ($0, Path(svg: $0.rawValue) ?? Path()) })
}

/// An icon in the colour of the text around it. VoiceOver skips it: the word beside it says the same.
struct Glyph: View {
    let icon: Icon
    var size = Size.icon

    init(_ icon: Icon, _ size: CGFloat = Size.icon) {
        self.icon = icon
        self.size = size
    }

    var body: some View {
        let scale = size / 24
        icon.path.applying(CGAffineTransform(scaleX: scale, y: scale))
            .stroke(style: StrokeStyle(lineWidth: icon.stroke * scale, lineCap: .round, lineJoin: .round))
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

/// An icon beside words that may run over several lines: level with the first, however large the text is.
struct LineGlyph: View {
    let icon: Icon
    let type: TypeStyle

    init(_ icon: Icon, _ type: TypeStyle) {
        self.icon = icon
        self.type = type
    }

    var body: some View {
        Text(verbatim: " ").type(type).hidden().accessibilityHidden(true)
            .frame(width: Size.icon).frame(minHeight: Size.icon)
            .overlay { Glyph(icon) }
    }
}

#if DEBUG && targetEnvironment(simulator)
#Preview {
    LazyVGrid(columns: [GridItem(.adaptive(minimum: 64))], spacing: Space.group) {
        ForEach(Icon.allCases, id: \.self) { Glyph($0, 40) }
    }
}
#endif
