import SwiftUI

/// What's so of one side of a thing, and the one thing to do about it.
struct FactRow<Actions: View>: View {
    let icon: Icon
    let title: String
    let lines: [String]
    @ViewBuilder let actions: Actions
    @Environment(\.isLargest) private var isLargest

    init(_ icon: Icon, _ title: String, _ lines: [String], @ViewBuilder actions: () -> Actions = { EmptyView() }) {
        self.icon = icon
        self.title = title
        self.lines = lines
        self.actions = actions()
    }

    var body: some View {
        HStack(spacing: Space.item) {
            Glyph(icon).foregroundStyle(Palette.faint)
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: 0) {
                    Text(title).type(.strong).foregroundStyle(Palette.text)
                    ForEach(lines, id: \.self) { Text($0).type(.meta).foregroundStyle(Palette.faint) }
                }
                .accessibilityElement(children: .combine)
                if isLargest { actions.padding(.leading, -Space.related) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            if !isLargest { actions.fixedSize().padding(.trailing, -Space.related) }
        }
        .buttonStyle(.words)
        .padding(.vertical, Space.related)
    }
}

/// How much of something is used.
struct Meter: View {
    let label: String
    let percent: Int
    var about: String?

    var body: some View {
        let isHot = percent >= 90
        VStack(alignment: .leading, spacing: Space.inside) {
            HStack(alignment: .firstTextBaseline, spacing: Space.related) {
                Text(label).type(.body).foregroundStyle(Palette.prose).frame(maxWidth: .infinity, alignment: .leading)
                Text("\(percent)% used").type(.strong).foregroundStyle(isHot ? Tone.failed.colour : Palette.text)
            }
            Capsule().fill(Palette.divider)
                .overlay {
                    GeometryReader { space in
                        (isHot ? Tone.failed.colour : Tone.working.colour).frame(width: space.size.width * CGFloat(min(max(percent, 0), 100)) / 100)
                    }
                    .clipShape(.capsule)
                }
                .overlay { Capsule().strokeBorder(Palette.outline) }
                .frame(height: 8)
            if let about { Text(about).type(.meta).foregroundStyle(Palette.faint) }
        }
        .accessibilityElement(children: .combine)
    }
}

/// Lines a machine wrote, as it wrote them.
struct LogLines: View {
    let lines: [String]

    var body: some View {
        Text(lines.joined(separator: "\n")).type(.ref).foregroundStyle(Palette.text)
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.item)
            .background(Palette.sunken, in: .rect(cornerRadius: Radius.media))
    }
}

/// Words to write, under what they're for.
struct WordField: View {
    let label: String
    @Binding var words: String
    var trouble: String?
    var isTall = false
    @FocusState.Binding var focus: String?

    var body: some View {
        let shape = RoundedRectangle(cornerRadius: Radius.control), isOn = focus == label
        VStack(alignment: .leading, spacing: Space.related) {
            Text(label).type(.metaStrong).foregroundStyle(Palette.text).accessibilityHidden(true)
            TextField("", text: $words, axis: isTall ? .vertical : .horizontal)
                .lineLimit(isTall ? 2...8 : 1...1)
                .type(.body)
                .foregroundStyle(Palette.text)
                .focused($focus, equals: label)
                .accessibilityLabel(label)
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.item)
                .frame(minHeight: Size.button)
                .background(Palette.raised, in: shape)
                .overlay {
                    shape.strokeBorder(trouble != nil ? Tone.failed.colour : isOn ? Palette.primary : Palette.outline, lineWidth: isOn || trouble != nil ? 2 : 1)
                }
                .contentShape(shape)
                .onTapGesture { focus = label }
            if let trouble { Notice(trouble, tone: .failed, icon: .stop) }
        }
    }
}
