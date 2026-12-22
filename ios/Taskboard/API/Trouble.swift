import Foundation

extension MacError {
    /// Why something wasn't done, for the owner. Nil when they called it off themselves.
    func words(on mac: String) -> String? {
        switch self {
        case .faceCancelled, .cancelled: nil
        case .unreachable: "\(mac) can’t be reached."
        case .lost: "\(mac) didn’t answer in time."
        case let .refused(refusal): refusal.text.isEmpty ? "\(mac) said no." : refusal.text
        case .pairAgain: "This iPhone has to be connected to \(mac) again."
        case .faceUnavailable: "Face ID isn’t available to Taskboard."
        case .locked: "Unlock this iPhone and try again."
        case .unreadable: "\(mac)’s answer couldn’t be read."
        }
    }
}
