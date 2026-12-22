import SwiftUI

extension AttributedString {
    /// What an agent wrote, with its Markdown shown as it was meant: code, bold and links. Its lines stay as they are.
    static func said(_ words: String) -> AttributedString {
        let lines = words.replacing(/(?m)^([ \t]*)[*+-][ \t]+/) { "\($0.1)• " }.replacing(/(?m)^#{1,6}[ \t]+/, with: "")
        guard var text = try? AttributedString(markdown: lines, options: .init(interpretedSyntax: .inlineOnlyPreservingWhitespace)) else {
            return AttributedString(words)
        }
        for run in text.runs {
            if let look = run.inlinePresentationIntent {
                if look.contains(.code) { text[run.range].font = TypeStyle.code } else if look.contains(.stronglyEmphasized) { text[run.range].font = TypeStyle.bold.font }
            }
            // Only what a browser can open.
            if let link = run.link, !["https", "http"].contains(link.scheme) { text[run.range].link = nil }
        }
        return text
    }
}
