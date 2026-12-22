import SwiftUI

/// One thing in a list: what kind it is, its title, and what's known of it. Rows are set apart by space, never boxed.
struct ItemRow<Under: View>: View {
    let icon: Icon
    let tone: Tone
    let title: String
    let about: Text
    /// It opens something.
    var leads = false
    /// There's nothing to say of it but what's under it.
    var hidesAbout = false
    @ViewBuilder let under: Under
    @Environment(\.isLargest) private var isLargest

    init(
        _ icon: Icon, _ tone: Tone, title: String, about: Text, leads: Bool = false, hidesAbout: Bool = false,
        @ViewBuilder under: () -> Under = { EmptyView() }
    ) {
        self.icon = icon
        self.tone = tone
        self.title = title
        self.about = about
        self.leads = leads
        self.hidesAbout = hidesAbout
        self.under = under()
    }

    var body: some View {
        HStack(alignment: .top, spacing: Space.item) {
            LineGlyph(icon, .strong).foregroundStyle(tone.colour)
            VStack(alignment: .leading, spacing: 0) {
                Text(title).type(.strong).foregroundStyle(Palette.text).lineLimit(isLargest ? nil : 3)
                if !hidesAbout { about.type(.meta).foregroundStyle(Palette.faint) }
                under.padding(.top, Space.related)
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if leads { Glyph(.go, 16).foregroundStyle(Palette.faint).frame(maxHeight: .infinity) }
        }
        .padding(.horizontal, Space.gutter)
        .padding(.vertical, Space.item)
        .accessibilityElement(children: .combine)
    }
}

extension Text {
    /// What's known of a thing, in one line: its state in the state's colour, then where it is.
    static func about(_ state: String? = nil, _ tone: Tone = .plain, _ rest: String?...) -> Text {
        let rest = rest.compactMap(\.self).joined(separator: " · ")
        guard let state else { return Text(rest) }
        let word = Text(state).font(TypeStyle.metaStrong.font).foregroundStyle(tone == .plain || tone == .idle ? Palette.faint : tone.colour)
        return rest.isEmpty ? word : Text("\(word) · \(rest)")
    }
}

struct GroupHeading: View {
    let title: String
    var count: Int?

    var body: some View {
        HStack(spacing: Space.related) {
            Text(title).type(.bold).foregroundStyle(Palette.text)
            if let count { Text(count, format: .number).type(.body).foregroundStyle(Palette.faint) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.group)
        .padding(.bottom, Space.inside)
        .accessibilityElement(children: .combine)
        .accessibilityAddTraits(.isHeader)
    }
}

/// What a list says when there's nothing in it.
struct QuietBlock: View {
    let title: String
    var text: String?

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            Text(title).type(.title).foregroundStyle(Palette.text)
            if let text { Text(text).type(.body).foregroundStyle(Palette.prose) }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.section)
        .padding(.bottom, Space.group)
        .accessibilityElement(children: .combine)
    }
}

/// Where rows will be, while the first read is on.
struct SkeletonRows: View {
    var count = 5
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isOut = false

    var body: some View {
        VStack(spacing: 0) {
            ForEach(0..<count, id: \.self) { place in
                HStack(alignment: .top, spacing: Space.item) {
                    bar.frame(width: Size.icon, height: Size.icon)
                    VStack(alignment: .leading, spacing: Space.related) {
                        bar.frame(height: 20).containerRelativeFrame(.horizontal) { width, _ in width * (place.isMultiple(of: 2) ? 0.7 : 0.55) }
                        bar.frame(height: 16).containerRelativeFrame(.horizontal) { width, _ in width * 0.37 }
                    }
                    Spacer(minLength: 0)
                }
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.item)
            }
        }
        .opacity(isOut ? 0.5 : 1)
        .onAppear {
            guard !reduceMotion else { return }
            withAnimation(.easeInOut(duration: 1.4).repeatForever()) { isOut = true }
        }
        .accessibilityElement()
        .accessibilityLabel("Loading")
    }

    private var bar: some View { RoundedRectangle(cornerRadius: Radius.tag).fill(Palette.sunken) }
}
