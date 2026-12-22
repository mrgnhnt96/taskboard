import SwiftUI

/// The design's colours, light and dark. The names and values are the tokens in design/phone/theme.tokens.json.
enum Palette {
    static let surface = pair(0xf6f7f9, 0x0f1216)
    static let raised = pair(0xffffff, 0x1a1f26)
    static let sunken = pair(0xe9ecf0, 0x232932)
    static let text = pair(0x1c2129, 0xe6e9ee)
    static let prose = pair(0x3d4652, 0xc3cad4)
    static let faint = pair(0x5f6b7a, 0xa1abb8)
    static let outline = pair(0x7f8896, 0x6f7a88)
    static let divider = pair(0xe2e6eb, 0x2a3039)
    static let primary = pair(0x3563e9, 0x466ae6)
    static let primaryPressed = pair(0x2c55d4, 0x3b5bd0)
    static let onPrimary = Color.white
    static let link = pair(0x2c55d4, 0x7c9cff)
    static let onStatus = pair(0xffffff, 0x0f1216)
    /// Behind pictures and the camera, and under shadows and scrims.
    static let media = pair(0x1c2129, 0x1c2129)
    static let onMedia = Color.white

    fileprivate static func pair(_ light: UInt32, _ dark: UInt32) -> Color {
        Color(uiColor: UIColor { UIColor(hex: $0.userInterfaceStyle == .dark ? dark : light) })
    }
}

/// The one state colour of a screen or a row. It always comes with an icon and a word.
enum Tone: CaseIterable {
    case needs, working, done, failed, goal, release, idle
    /// Nothing waits.
    case plain

    var colour: Color {
        switch self {
        case .needs: Self.needsColour
        case .working: Self.workingColour
        case .done: Self.doneColour
        case .failed: Self.failedColour
        case .goal: Self.goalColour
        case .release: Self.releaseColour
        case .idle, .plain: Palette.outline
        }
    }

    /// Behind the header.
    var tint: Color {
        switch self {
        case .needs: Self.needsTint
        case .working: Self.workingTint
        case .done: Self.doneTint
        case .failed: Self.failedTint
        case .goal: Self.goalTint
        case .release: Self.releaseTint
        case .idle: Palette.sunken
        case .plain: Palette.surface
        }
    }

    var onTint: Color {
        switch self {
        case .needs: Self.onNeedsTint
        case .working: Self.onWorkingTint
        case .done: Self.onDoneTint
        case .failed: Self.failedColour
        case .goal: Self.goalColour
        case .release: Self.releaseColour
        case .idle: Palette.prose
        case .plain: Palette.faint
        }
    }

    // Made once: they're asked for with every row that's drawn.
    private static let needsColour = Palette.pair(0xc2410c, 0xf59e5b)
    private static let needsTint = Palette.pair(0xfdece3, 0x3a2415)
    private static let onNeedsTint = Palette.pair(0x9a3409, 0xf7b98a)
    private static let workingColour = Palette.pair(0x3563e9, 0x7c9cff)
    private static let workingTint = Palette.pair(0xe8eefd, 0x1f2a47)
    private static let onWorkingTint = Palette.pair(0x2447b8, 0xa9bcff)
    private static let doneColour = Palette.pair(0x1a7d45, 0x4cc38a)
    private static let doneTint = Palette.pair(0xe3f4ea, 0x16301f)
    private static let onDoneTint = Palette.pair(0x17693a, 0x7fd9a9)
    private static let failedColour = Palette.pair(0xb42318, 0xf47067)
    private static let failedTint = Palette.pair(0xfde8e7, 0x3b1a19)
    private static let goalColour = Palette.pair(0x5b3fc4, 0xa996f5)
    private static let goalTint = Palette.pair(0xf1edfd, 0x2a2347)
    private static let releaseColour = Palette.pair(0x0e7490, 0x4fc3d9)
    private static let releaseTint = Palette.pair(0xe0f3f7, 0x123139)
}

private extension UIColor {
    convenience init(hex: UInt32) {
        let part = { (shift: UInt32) in CGFloat(hex >> shift & 0xff) / 255 }
        self.init(red: part(16), green: part(8), blue: part(0), alpha: 1)
    }
}
