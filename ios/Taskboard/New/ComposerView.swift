import SwiftUI

/// The form for a new task, goal, idea or backlog item.
struct ComposerView: View {
    let composer: Composer
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.openURL) private var openURL
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @FocusState private var focus: Composer.Field?
    @AccessibilityFocusState private var isOnTitle: Bool

    /// Typing where the screen is short of height: only the words and what sends them fit. The largest text scrolls instead.
    private var isTight: Bool { focus != nil && isLow && !isLargest }

    var body: some View {
        @Bindable var composer = composer
        VStack(spacing: 0) {
            bar
            if isLargest {
                ScrollView {
                    VStack(spacing: 0) {
                        words
                        options
                        dock
                    }
                }
                .scrollDismissesKeyboard(.interactively)
            } else {
                words.frame(maxHeight: .infinity, alignment: .top).background { Palette.raised.ignoresSafeArea(edges: isTight ? [.horizontal, .bottom] : .horizontal).onTapGesture { focus = nil } }
                if !isTight {
                    options
                    dock
                }
            }
        }
        .background(Palette.surface.ignoresSafeArea())
        .animation(.move.still(reduceMotion), value: composer.isListening)
        .opens($composer.sheet) { sheet in
            switch sheet {
            case .kinds: KindsSheet(composer: composer)
            case .projects: ProjectsSheet(composer: composer)
            case .keep: KeepSheet(composer: composer)
            case let .clash(words): ClashSheet(composer: composer, words: words)
            case let .match(matches): MatchSheet(composer: composer, matches: matches)
            }
        }
        .interactiveDismissDisabled()
        .tint(Palette.link)
        .onAppear {
            isOnTitle = true
            if composer.thing != .goal, composer.sheet == nil { focus = .words }
        }
        .onChange(of: composer.isMissing) { if composer.isMissing { focus = .words } }
        .onDisappear { composer.stopListening() }
    }

    // MARK: - The bar

    private var bar: some View {
        Group {
            if isLargest {
                ViewThatFits(in: .horizontal) {
                    HStack(spacing: 0) {
                        cancel
                        kind
                        Spacer(minLength: 0)
                    }
                    VStack(alignment: .leading, spacing: 0) {
                        cancel
                        kind
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            } else {
                ZStack {
                    kind
                    HStack {
                        cancel
                        Spacer()
                        if isTight { mainButton(isSmall: true) }
                    }
                }
            }
        }
        .padding(.horizontal, Space.related)
        .frame(minHeight: Size.button)
        .background { Palette.raised.ignoresSafeArea(edges: [.top, .horizontal]) }
    }

    private var cancel: some View {
        Button { composer.leave() } label: {
            Text("Cancel").type(.body).lineLimit(1).foregroundStyle(Palette.text).padding(.horizontal, Space.related).frame(minHeight: Size.hit).contentShape(.rect)
        }
        .buttonStyle(.plain)
    }

    private var kind: some View {
        Button { composer.sheet = .kinds } label: {
            HStack(spacing: Space.inside) {
                Text(composer.thing.title).type(.strong).lineLimit(1)
                Glyph(.down, 16)
            }
            .foregroundStyle(Palette.text)
            .padding(.horizontal, Space.related)
            .frame(minHeight: Size.hit)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityLabel("New \(composer.thing.title.lowercased())")
        .accessibilityHint("Changes what this is")
        .accessibilityFocused($isOnTitle)
    }

    // MARK: - The words

    private var words: some View {
        VStack(alignment: .leading, spacing: 0) {
            fields
            trouble
            if composer.isListening {
                VoiceBars(levels: composer.levels)
            } else if composer.thing == .goal {
                Rectangle().fill(focus == nil ? Palette.outline : Palette.link).frame(height: focus == nil ? 1 : 2).ignoresSafeArea(edges: .horizontal)
            }
        }
        .background { if isLargest { Palette.raised.ignoresSafeArea(edges: .horizontal) } }
    }

    @ViewBuilder private var fields: some View {
        if composer.thing == .goal {
            ComposerField(composer: composer, field: .words, label: "What should be true when it’s done?", type: .title, isLined: false, focus: $focus)
                .padding(.horizontal, Space.gutter)
        } else {
            let layout = isLow && !isLargest ? AnyLayout(HStackLayout(alignment: .top, spacing: Space.group)) : AnyLayout(VStackLayout(alignment: .leading, spacing: Space.group))
            layout {
                ComposerField(composer: composer, field: .words, label: "Title", type: .title, isLine: true, focus: $focus)
                ComposerField(composer: composer, field: .detail, label: "Details", type: .body, focus: $focus)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.bottom, Space.item)
            .frame(maxHeight: isLargest ? nil : .infinity, alignment: .top)
        }
    }

    @ViewBuilder private var trouble: some View {
        let words: String? = if composer.isMissing {
            composer.thing == .goal ? "Say or write what you want first." : "Give it a title first."
        } else {
            switch composer.listenTrouble {
            case .denied: "The microphone is off for Taskboard."
            case .unavailable: "Dictation isn’t available right now."
            case nil: nil
            }
        }
        if let words {
            Notice(words, tone: .failed, icon: .stop) {
                if !composer.isMissing, composer.listenTrouble == .denied {
                    Button("Open Settings") { openURL(URL(string: UIApplication.openSettingsURLString)!) }
                }
            }
            .buttonStyle(.words)
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.related)
            .accessibilityElement(children: .contain)
        }
    }

    // MARK: - The options

    private var options: some View {
        VStack(spacing: 0) {
            if composer.thing == .issue { IssueKinds(kind: composer.draft.kind) { composer.setKind($0) } }
            Button { composer.sheet = .projects } label: {
                OptionRow(icon: .folder, label: "Project") {
                    Text(composer.home?.project ?? "None").type(.strong).foregroundStyle(Palette.text).lineLimit(isLargest ? nil : 1)
                    Glyph(.down, 16).foregroundStyle(Palette.faint)
                }
            }
            .buttonStyle(.wholeRow)
            if composer.thing == .goal {
                SwitchRow(icon: .face, label: "Run it as soon as it’s planned", isOn: Binding { composer.draft.run } set: { composer.setRun($0) })
            }
            if composer.thing == .idea {
                SwitchRow(icon: .search, label: "Research it first", isOn: Binding { composer.draft.dig } set: { composer.setDig($0) })
            }
        }
        .padding(.vertical, Space.related)
    }

    // MARK: - The buttons

    private var dock: some View {
        VStack(spacing: Space.item) {
            if let home = composer.home, let lost = Lost.item(on: home.mac.reading) {
                Notice(lost, tone: .failed)
            } else if let failure = composer.failure {
                Notice(failure.words, tone: .failed, icon: .stop) {
                    Button(failure.again) { Task { await composer.send(failure.how) } }
                }
                .buttonStyle(.words)
                .accessibilityElement(children: .contain)
            }
            let layout = isLargest ? AnyLayout(VStackLayout(alignment: .leading, spacing: Space.related)) : AnyLayout(HStackLayout(spacing: Space.related))
            layout {
                if !composer.isListening, !isSpeaking {
                    Button(action: listen) { Glyph(.mic) }
                        .buttonStyle(RoundButton())
                        .accessibilityLabel("Dictate")
                    if composer.thing == .task, composer.canStart {
                        Button("Save") { Task { await composer.send(.save) } }.buttonStyle(.quiet).disabled(isOff)
                    }
                }
                mainButton(isSmall: false)
            }
        }
        .padding(.horizontal, Space.gutter)
        .padding(.vertical, Space.item)
        .background(Palette.surface.ignoresSafeArea(edges: .bottom))
        .overlay(alignment: .top) { Rectangle().fill(Palette.divider).frame(height: 1) }
    }

    /// A goal starts with speaking it.
    private var isSpeaking: Bool { composer.thing == .goal && composer.draft.words.trimmed.isEmpty }
    private var isOff: Bool { composer.isSending || composer.home.map { $0.mac.isGone } ?? true }

    @ViewBuilder private func mainButton(isSmall: Bool) -> some View {
        let look = Pill(look: isSmall ? .bar : .main)
        if composer.isListening {
            Button { composer.stopListening() } label: { IconLabel("Done", .tick) }.buttonStyle(look)
        } else if isSpeaking {
            Button(action: listen) { IconLabel(isSmall ? "Speak" : "Speak your goal", .mic) }.buttonStyle(look)
        } else {
            Button { Task { await composer.send() } } label: {
                IconLabel(composer.isSending ? "Sending…" : composer.sendLabel, composer.needsFace && !isSmall ? .face : nil)
            }
            .buttonStyle(look)
            .disabled(isOff)
        }
    }

    private func listen() {
        focus = nil
        Haptic.press.play()
        Task { await composer.listen() }
    }
}

// MARK: - Its parts

/// A button's words with an icon before them.
struct IconLabel: View {
    let words: String
    let icon: Icon?

    init(_ words: String, _ icon: Icon?) {
        self.words = words
        self.icon = icon
    }

    var body: some View {
        HStack(spacing: Space.related) {
            if let icon { Glyph(icon, 20) }
            Text(words)
        }
    }
}

private struct RoundButton: ButtonStyle {
    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .foregroundStyle(Palette.text)
            .frame(width: Size.button, height: Size.button)
            .background(Palette.sunken, in: .circle)
            .contentShape(.circle)
            .modifier(Pressed(configuration.isPressed, scale: 0.94))
    }
}

/// A field that takes both typing and dictation, with the cursor kept in step.
private struct ComposerField: View {
    let composer: Composer
    let field: Composer.Field
    let label: String
    let type: TypeStyle
    /// A title: it wraps, but holds no line breaks.
    var isLine = false
    /// A line under it. A goal's is drawn for the whole page.
    var isLined = true
    @FocusState.Binding var focus: Composer.Field?
    @Environment(\.isLargest) private var isLargest
    @State private var selection: TextSelection?

    init(
        composer: Composer, field: Composer.Field, label: String, type: TypeStyle, isLine: Bool = false, isLined: Bool = true,
        focus: FocusState<Composer.Field?>.Binding
    ) {
        self.composer = composer
        self.field = field
        self.label = label
        self.type = type
        self.isLine = isLine
        self.isLined = isLined
        _focus = focus
    }

    var body: some View {
        let isHearing = composer.isListening && composer.field == field, isFocused = focus == field
        VStack(alignment: .leading, spacing: Space.inside) {
            Text(label).type(.metaStrong).foregroundStyle(Palette.text).accessibilityHidden(true).onTapGesture { focus = field }
            editor
                .type(type)
                .fontWeight(type == .title ? .medium : nil)
                .foregroundStyle(Palette.text)
                .focused($focus, equals: field)
                .accessibilityLabel(label)
            if isLined {
                Rectangle().fill(isHearing ? Tone.working.colour : isFocused ? Palette.link : Palette.outline)
                    .frame(height: isHearing || isFocused ? 2 : 1)
            }
        }
        .padding(.top, Space.item)
        .onChange(of: selection) { composer.moved(to: range, in: field) }
        .onChange(of: focus) { if focus == field { composer.moved(to: range, in: field) } }
        .onChange(of: composer.moves) { follow() }
    }

    @ViewBuilder private var editor: some View {
        if isLine {
            TextField("", text: Binding { composer.text(field) } set: { typeLine($0) }, selection: $selection, axis: .vertical)
                .submitLabel(.next)
                .onSubmit { focus = .detail }
        } else if isLined || isLargest {
            // As tall as its words and never under two lines, or a goal's three. Past the room there is, it scrolls.
            ZStack(alignment: .topLeading) {
                Text(verbatim: isLined ? " \n " : " \n \n ")
                Text(verbatim: composer.text(field) + " ")
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .hidden()
            .accessibilityHidden(true)
            .overlay { page }
        } else {
            page.frame(minHeight: Size.hit)
        }
    }

    private var page: some View {
        TextEditor(text: Binding { composer.text(field) } set: { composer.type($0, in: field) }, selection: $selection)
            .scrollContentBackground(.hidden)
            .scrollDismissesKeyboard(.interactively)
            // The text view's own margins.
            .padding(.horizontal, -5)
            .padding(.vertical, -Space.related)
    }

    /// A title wraps but stays one line: Return goes on to the details, and pasted lines are joined.
    private func typeLine(_ new: String) {
        let old = composer.text(field)
        guard new.contains(where: \.isNewline) else { return composer.type(new, in: field) }
        let isReturn = new.count == old.count + 1 && new.filter { !$0.isNewline } == old
        composer.type(isReturn ? old : new.split(whereSeparator: \.isNewline).joined(separator: " "), in: field)
        if isReturn { focus = .detail }
    }

    /// The selection as counts of characters. One from before the text changed says nothing.
    private var range: Range<Int>? {
        let text = composer.text(field)
        guard case let .selection(range)? = selection?.indices, range.upperBound <= text.endIndex else { return nil }
        let start = text.distance(from: text.startIndex, to: range.lowerBound)
        return start..<start + text.distance(from: range.lowerBound, to: range.upperBound)
    }

    private func follow() {
        guard composer.field == field, focus == field, let place = composer.cursor?.lowerBound else { return }
        let text = composer.text(field)
        selection = TextSelection(insertionPoint: text.index(text.startIndex, offsetBy: place, limitedBy: text.endIndex) ?? text.endIndex)
    }
}

/// How loud it's been, newest at the right.
private struct VoiceBars: View {
    let levels: [Double]
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        HStack(alignment: .bottom, spacing: 3) {
            ForEach(levels.indices, id: \.self) { place in
                Capsule().fill(Tone.working.colour).frame(maxWidth: .infinity)
                    .frame(height: reduceMotion ? 12 : 4 + levels[place] * 44)
            }
        }
        .frame(height: 56, alignment: .bottom)
        .animation(.linear(duration: 0.08), value: levels)
        .accessibilityElement()
        .accessibilityLabel("Listening")
    }
}

private struct OptionRow<Value: View>: View {
    let icon: Icon
    let label: String
    @ViewBuilder let value: Value
    @Environment(\.isLargest) private var isLargest

    var body: some View {
        let layout = isLargest ? AnyLayout(VStackLayout(alignment: .leading, spacing: 0)) : AnyLayout(HStackLayout(spacing: Space.item))
        HStack(spacing: Space.item) {
            Glyph(icon).foregroundStyle(Palette.faint)
            layout {
                Text(label).type(.body).foregroundStyle(Palette.text).multilineTextAlignment(.leading).frame(maxWidth: .infinity, alignment: .leading)
                HStack(spacing: Space.related) { value }
            }
        }
        .padding(.horizontal, Space.gutter)
        .frame(minHeight: Size.button)
    }
}

private struct SwitchRow: View {
    let icon: Icon
    let label: String
    @Binding var isOn: Bool

    var body: some View {
        HStack(spacing: Space.item) {
            Glyph(icon).foregroundStyle(Palette.faint)
            Toggle(label, isOn: $isOn).type(.body).foregroundStyle(Palette.text).toggleStyle(.board)
        }
        .padding(.horizontal, Space.gutter)
        .frame(minHeight: Size.button)
        .onChange(of: isOn) { Haptic.choose.play() }
    }
}

private struct IssueKinds: View {
    let kind: IssueRow.Kind
    let choose: (IssueRow.Kind) -> Void

    private static let all: [(kind: IssueRow.Kind, name: String)] = [(.bug, "Bug"), (.gap, "Gap"), (.follow, "Follow-up"), (.clean, "Clean-up")]

    var body: some View {
        ScrollView(.horizontal) {
            HStack(spacing: Space.related) {
                ForEach(Self.all, id: \.kind) { one in
                    let isChosen = one.kind == kind
                    Button {
                        Haptic.choose.play()
                        choose(one.kind)
                    } label: {
                        HStack(spacing: Space.inside) {
                            if isChosen { Glyph(.tick, 16).foregroundStyle(Palette.primary) }
                            Text(one.name).type(.metaStrong)
                        }
                        .foregroundStyle(Palette.text)
                        .padding(.horizontal, Space.gutter)
                        .frame(minHeight: Size.hit)
                        .background(Palette.raised, in: .capsule)
                        .overlay { Capsule().strokeBorder(isChosen ? Palette.primary : Palette.outline, lineWidth: isChosen ? 2 : 1) }
                        .contentShape(.capsule)
                    }
                    .buttonStyle(.plain)
                    .accessibilityAddTraits(isChosen ? .isSelected : [])
                }
            }
            .padding(.horizontal, Space.gutter)
        }
        .scrollIndicators(.hidden)
        .padding(.vertical, Space.related)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Kind")
    }
}
