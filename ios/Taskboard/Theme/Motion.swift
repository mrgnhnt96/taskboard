import SwiftUI

extension Animation {
    static let press = Animation.easeOut(duration: 0.08)
    static let fade = Animation.linear(duration: 0.16)
    static let move = Animation.timingCurve(0.2, 0, 0, 1, duration: 0.24)
    /// `move` with a little bounce.
    static let spring = Animation.timingCurve(0.3, 1.3, 0.5, 1, duration: 0.24)
    static let recolour = Animation.timingCurve(0.2, 0, 0, 1, duration: 0.32)

    /// With Reduce Motion on, everything that moves fades instead.
    func still(_ reduceMotion: Bool) -> Animation { reduceMotion ? .fade : self }
}

extension AnyTransition {
    static func rise(_ reduceMotion: Bool) -> AnyTransition { reduceMotion ? .opacity : .offset(y: 16).combined(with: .opacity) }
}

/// What the owner feels. Each has one meaning everywhere.
@MainActor
enum Haptic {
    /// An answer, a tab or a Mac was chosen.
    case choose
    /// New, opening a sheet, a code that was found.
    case press
    /// The Mac has it.
    case sent
    /// It didn't happen.
    case refused

    func play() {
        switch self {
        case .choose: UISelectionFeedbackGenerator().selectionChanged()
        case .press: UIImpactFeedbackGenerator(style: .light).impactOccurred()
        case .sent: UINotificationFeedbackGenerator().notificationOccurred(.success)
        case .refused: UINotificationFeedbackGenerator().notificationOccurred(.error)
        }
    }
}
