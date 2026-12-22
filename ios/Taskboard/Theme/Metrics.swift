import SwiftUI

enum Space {
    static let inside: CGFloat = 4
    static let related: CGFloat = 8
    static let item: CGFloat = 12
    static let gutter: CGFloat = 16
    static let group: CGFloat = 24
    static let section: CGFloat = 32
}

enum Size {
    /// The least a finger needs.
    static let hit: CGFloat = 44
    static let button: CGFloat = 52
    static let new: CGFloat = 60
    static let icon: CGFloat = 24
    /// The widest a row of buttons or the tab bar gets.
    static let bar: CGFloat = 520
}

enum Radius {
    static let tag: CGFloat = 8
    static let media: CGFloat = 12
    static let control: CGFloat = 16
    static let sheet: CGFloat = 24
}
