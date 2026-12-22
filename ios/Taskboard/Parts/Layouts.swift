import SwiftUI

extension EnvironmentValues {
    /// The accessibility text sizes: things side by side go under each other.
    var isLargest: Bool { dynamicTypeSize.isAccessibilitySize }
    /// An iPhone on its side.
    var isLow: Bool { verticalSizeClass == .compact }
}
