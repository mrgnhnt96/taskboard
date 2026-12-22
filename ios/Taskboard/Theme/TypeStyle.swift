import SwiftUI

/// The sizes of text. All of them grow with the size the owner chose in Settings.
enum TypeStyle: CaseIterable {
    case headline, title, bold, body, strong, meta, metaStrong, label, tab, tabCurrent, ref

    private var look: (face: String, size: CGFloat, like: Font.TextStyle, line: CGFloat) {
        switch self {
        case .headline: (Self.boldFace, 28, .title, 1.2)
        case .title: (Self.boldFace, 22, .title2, 1.25)
        case .bold: (Self.boldFace, 17, .body, 1.35)
        case .body: (Self.regularFace, 17, .body, 1.4)
        case .strong: (Self.mediumFace, 17, .body, 1.35)
        case .meta: (Self.regularFace, 15, .subheadline, 1.4)
        case .metaStrong: (Self.mediumFace, 15, .subheadline, 1.4)
        case .label: (Self.mediumFace, 13, .footnote, 1.4)
        case .tab: (Self.mediumFace, 11, .caption2, 1.2)
        case .tabCurrent: (Self.boldFace, 11, .caption2, 1.2)
        case .ref: ("JetBrainsMono-Regular", 13, .footnote, 1.4)
        }
    }

    var face: String { look.face }
    var font: Font { .custom(look.face, size: look.size, relativeTo: look.like) }
    var line: CGFloat { look.line }

    /// Code among other words, in their size.
    static let code = Font.custom("JetBrainsMono-Regular", size: 15, relativeTo: .body)

    private static let regularFace = "AtkinsonHyperlegibleNext-Regular"
    private static let mediumFace = "AtkinsonHyperlegibleNext-Medium"
    private static let boldFace = "AtkinsonHyperlegibleNext-Bold"
}

extension View {
    func type(_ style: TypeStyle) -> some View {
        font(style.font).lineHeight(.multiple(factor: style.line))
    }
}
