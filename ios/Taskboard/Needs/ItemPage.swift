import SwiftUI

/// One item, by its Mac and key. It may be opened from outside the list, so it's looked up when it isn't known yet.
struct ItemPage: View {
    let mac: String
    let key: String
    /// The notification that opened it, whose words stand in for an item that can't be read.
    var alert: Place?
    @Environment(Frame.self) private var frame
    @State private var matter: Matter?
    @State private var isGone = false
    @State private var trouble: String?

    var body: some View {
        Group {
            if let matter = matter ?? frame.desk.matter(mac, key) {
                MatterPage(matter: matter).id(ObjectIdentifier(matter))
            } else {
                NeedsPage(title: alert?.title ?? "", tone: .plain, isDocked: isGone) {
                    if let alert {
                        VStack(alignment: .leading, spacing: Space.related) {
                            Text(alert.title).type(.headline).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                            if !alert.about.isEmpty { Text(alert.about).type(.strong).foregroundStyle(Palette.text) }
                            Text(alert.text).type(.body).foregroundStyle(Palette.prose)
                        }
                        .padding(.horizontal, Space.gutter)
                        .padding(.vertical, Space.group)
                    }
                    if isGone {
                        QuietBlock(title: "It doesn’t need you now")
                    } else if let trouble = frame.macs[mac].flatMap({ Lost.item(on: $0.reading) }) ?? trouble {
                        QuietBlock(title: trouble)
                    } else {
                        SkeletonRows(count: 3)
                    }
                } dock: {
                    Button("Back to Needs me") { frame.paths[.needs] = nil }.buttonStyle(.quiet)
                }
            }
        }
        // Again once its Mac is heard.
        .task(id: frame.macs[mac]?.isConnected) { await find() }
    }

    private func find() async {
        // It's the page's own from here on, even when the list lets go of it.
        if matter == nil { matter = frame.desk.matter(mac, key) }
        guard matter == nil else { return }
        guard let store = frame.macs[mac] else { return isGone = true }
        if let item = frame.desk.heldItem(key, on: store) { return matter = frame.desk.matter(store, item) }
        do throws(MacError) {
            if let item = try await frame.desk.find(key, on: store) { matter = frame.desk.matter(store, item) } else { isGone = true }
            trouble = nil
        } catch {
            trouble = error.why(on: store)
        }
    }
}

/// A page on top of the list: a way back that keeps the title in sight, its contents, and what can be done at the bottom.
struct NeedsPage<Content: View, End: View, Dock: View>: View {
    let title: String
    let tone: Tone
    let isDocked: Bool
    @ViewBuilder let content: Content
    @ViewBuilder let end: End
    @ViewBuilder let dock: Dock
    @Environment(\.dismiss) private var dismiss
    @State private var isScrolled = false

    init(
        title: String, tone: Tone, isDocked: Bool = true, @ViewBuilder content: () -> Content, @ViewBuilder end: () -> End = { EmptyView() },
        @ViewBuilder dock: () -> Dock = { EmptyView() }
    ) {
        self.title = title
        self.tone = tone
        self.isDocked = isDocked && Dock.self != EmptyView.self
        self.content = content()
        self.end = end()
        self.dock = dock()
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 0) { content }.frame(maxWidth: .infinity, alignment: .leading)
        }
        .scrollDismissesKeyboard(.interactively)
        .onScrollGeometryChange(for: Bool.self) { $0.contentOffset.y + $0.contentInsets.top > 56 } action: { isScrolled = $1 }
        .safeAreaInset(edge: .top, spacing: 0) {
            HStack(spacing: Space.related) {
                Button { dismiss() } label: {
                    Glyph(.back).foregroundStyle(Palette.text).frame(width: Size.hit, height: Size.hit).contentShape(.rect)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Back to Needs me")
                Text(title).type(.strong).foregroundStyle(Palette.text).lineLimit(1)
                    .frame(maxWidth: .infinity)
                    .opacity(isScrolled ? 1 : 0)
                    .animation(.fade, value: isScrolled)
                    .accessibilityHidden(true)
                end.frame(minWidth: Size.hit)
            }
            .padding(.leading, Space.related)
            .padding(.trailing, Space.gutter)
            .frame(minHeight: Size.button)
            .background { tone.tint.ignoresSafeArea() }
        }
        .safeAreaInset(edge: .bottom, spacing: 0) {
            if isDocked { Docked { dock } }
        }
        .background(Palette.surface)
        .background { SwipeBack() }
        .animation(.recolour, value: tone)
        .toolbarVisibility(.hidden, for: .navigationBar)
    }
}

private struct Docked<Content: View>: View {
    @ViewBuilder let content: Content

    var body: some View {
        VStack(spacing: Space.item) { content }
            .frame(maxWidth: Size.bar)
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.item)
            .frame(maxWidth: .infinity)
            .background { Palette.surface.ignoresSafeArea() }
            .overlay(alignment: .top) { Palette.divider.frame(height: 1) }
    }
}

/// What an item is, all there is to know to decide, and the ways to.
private struct MatterPage: View {
    let matter: Matter
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var sheet: NeedsSheet?
    @State private var task: Page<BoardTask>?
    @FocusState private var typing: Int?
    @AccessibilityFocusState private var isOnTitle: Bool

    /// What has a button at the bottom.
    private static let decides: Set<Can> = [.answer, .pick, .approve, .changes, .done, .continue, .tryAgain, .resume, .run]

    var body: some View {
        // With the keyboard up there's no room for the dock: Send is beside the words.
        let isInline = isLow && typing != nil
        let isDocked = matter.outcome != nil || matter.item.plan != nil || matter.mac.isGone || matter.deed.failure != nil || !Self.decides.isDisjoint(with: matter.item.can)
        NeedsPage(title: matter.item.headline, tone: matter.tone, isDocked: isDocked && !isInline) {
            field
            details.padding(.horizontal, Space.gutter).padding(.vertical, Space.group)
        } end: {
            if matter.canPutOff { later }
        } dock: {
            dock
        }
        .animation(.move.still(reduceMotion), value: matter.outcome)
        .animation(.move.still(reduceMotion), value: matter.deed.failure)
        .opens($sheet) { sheet in sheet.view { frame.paths[.needs] = nil } }
        .onAppear {
            isOnTitle = true
            if task == nil, let ref = matter.item.ref, matter.item.goalRef != ref { task = matter.mac.task(ref) }
        }
        .task(id: "\(matter.missed) \(matter.mac.isConnected)") {
            if matter.missed > 0, matter.mac.isConnected { await matter.check() }
        }
    }

    private var later: some View {
        Button {
            Haptic.press.play()
            sheet = .later(matter)
        } label: {
            HStack(spacing: Space.related) {
                Glyph(.clock, 20)
                Text("Later")
            }
        }
        .buttonStyle(.onBar)
        .disabled(matter.isOff)
        .fixedSize()
    }

    private var field: some View {
        VStack(alignment: .leading, spacing: 0) {
            VStack(alignment: .leading, spacing: Space.related) {
                StateLine(matter: matter)
                Text(matter.item.headline).type(.title).foregroundStyle(Palette.text)
                    .accessibilityAddTraits(.isHeader)
                    .accessibilityFocused($isOnTitle)
                VStack(alignment: .leading, spacing: Space.inside) {
                    HoldsLine(item: matter.item)
                    Text.about(nil, .plain, matter.item.ref, matter.item.project, frame.name(of: matter.mac)).type(.meta)
                    if let goal = matter.item.goal, goal.name != matter.item.title {
                        HStack(alignment: .firstTextBaseline, spacing: Space.inside) {
                            Glyph(.goals, 16).alignmentGuide(.firstTextBaseline) { $0[.bottom] - 3 }
                            Text(goal.name).type(.meta)
                        }
                        .accessibilityElement(children: .combine)
                    }
                }
                .foregroundStyle(Palette.faint)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.top, Space.related)
            .padding(.bottom, Space.gutter)
            MatterThread(matter: matter)
        }
        .modifier(Tinted(tone: matter.tone))
    }

    // MARK: - What there is to know

    @ViewBuilder private var details: some View {
        let item = matter.item
        switch item.kind {
        case .question:
            if matter.outcome == nil {
                Columns { background("Background") } second: { QuestionParts(matter: matter, typing: $typing, isInline: isLow && typing != nil) }
            } else {
                VStack(alignment: .leading, spacing: Space.group) {
                    if let said = matter.said { Section("Your answer") { Prose(said) } }
                    background("Background")
                }
            }
        case .design:
            Columns { DesignLinks(matter: matter) } second: {
                if let changes = item.changes ?? task?.value?.result ?? item.background { Section("What it changes") { Prose(changes) } }
            }
        case .todo:
            Columns {
                if let steps = item.steps, !steps.isEmpty {
                    Section("Steps") { ForEach(steps.indices, id: \.self) { StepRow(number: $0 + 1, text: steps[$0]) } }
                } else if let steps = task?.value?.detail ?? (item.text == item.title ? nil : item.text), !steps.isBlank { Section("Steps") { Prose(steps) } }
            } second: { background("Why it’s yours") }
        case .stage:
            Columns {
                LongText(matter: matter, field: "text", text: item.text)
                tasks("Finished", item.finished, icon: .tick)
            } second: {
                tasks("Next", item.next)
            }
        case .failed:
            VStack(alignment: .leading, spacing: Space.group) {
                Section("What failed") { LongText(matter: matter, field: "text", text: item.text) }
                background("Background")
            }
        case .lost:
            VStack(alignment: .leading, spacing: Space.group) {
                LongText(matter: matter, field: "text", text: item.text)
                let task = task?.value, title = task.map { "Last update, \(Lost.time($0.updatedAt, now: .now))" } ?? "Last update"
                if item.background?.isBlank ?? true, let latest = task?.latest, !latest.isBlank {
                    Section(title) { Prose(latest) }
                } else {
                    background(title)
                }
            }
        case .plan:
            PlanStages(matter: matter)
        case .alert, .unknown:
            VStack(alignment: .leading, spacing: Space.group) {
                if item.text != item.title { LongText(matter: matter, field: "text", text: item.text) }
                background("Background")
            }
        }
    }

    @ViewBuilder private func background(_ title: String) -> some View {
        if let text = matter.item.background, !text.isBlank { Section(title) { LongText(matter: matter, field: "background", text: text) } }
    }

    @ViewBuilder private func tasks(_ title: String, _ titles: [String]?, icon: Icon? = nil) -> some View {
        if let titles, !titles.isEmpty { Section(title) { ForEach(titles.indices, id: \.self) { BulletRow(titles[$0], icon: icon) } } }
    }

    // MARK: - What to do about it

    @ViewBuilder private var dock: some View {
        if matter.canTakeBack {
            trouble
            ButtonRow {
                Button("Change answer") {
                    Task { await matter.change { if matter.questions.isEmpty { typing = 0 } } }
                }
                .buttonStyle(.quiet)
                Button("Send now") { Task { await matter.sendHeld() } }.buttonStyle(.main)
            }
            .disabled(matter.isOff)
            next.buttonStyle(.words)
        } else if matter.outcome != nil {
            next.buttonStyle(.quiet)
        } else {
            trouble
            actions.disabled(matter.isOff)
        }
    }

    @ViewBuilder private var trouble: some View {
        if matter.mac.isGone, let words = Lost.item(on: matter.mac.reading) {
            Notice(words, tone: .failed) { Button("Try again") { matter.mac.tryNow() } }.buttonStyle(.words)
        } else {
            DeedNotice(deed: matter.deed, isOff: matter.isOff)
        }
    }

    private var next: some View {
        let next = frame.desk.next(after: matter)
        return Button(next.map { "Next: \($0.item.headline)" } ?? "Back to Needs me") {
            var path = NavigationPath()
            if let next { path.append(next.place) }
            frame.paths[.needs] = path
        }
        .lineLimit(2)
    }

    @ViewBuilder private var actions: some View {
        let can = Set(matter.item.can)
        switch matter.item.kind {
        case .question where can.contains(.answer) || can.contains(.pick):
            if matter.isReady {
                SendButtons(matter: matter).transition(.opacity)
            } else {
                Text(missing).type(.meta).foregroundStyle(Palette.faint).frame(minHeight: Size.button)
            }
        case .design where can.contains(.approve) || can.contains(.changes):
            ButtonRow {
                if can.contains(.changes) { Button("Send back") { sheet = .sendBack(matter) }.buttonStyle(.quiet) }
                if can.contains(.approve) { act("Approve") { await matter.approve() } }
            }
        case .todo where can.contains(.done):
            HStack(spacing: Space.related) {
                if !can.isDisjoint(with: [.notNeeded, .cantDo, .waiting]) {
                    Button { sheet = .other(matter) } label: { Glyph(.more) }
                        .buttonStyle(.quiet)
                        .frame(width: 68)
                        .accessibilityLabel("Other answers")
                }
                act("Done") { await matter.markDone() }
            }
        case .stage where can.contains(.continue):
            act("Continue", .continue) { await matter.carryOn() }
        case .failed where can.contains(.tryAgain):
            ButtonRow {
                if let stage {
                    Button { Task { await matter.skip(for: stage) } } label: { FaceLabel("Go on without it", asks: stage.faceId.contains(.continue)) }
                        .buttonStyle(.quiet)
                }
                act("Try again", .tryAgain) { await matter.tryAgain() }
            }
        case .lost where can.contains(.resume):
            act("Restart", .resume) { await matter.restart() }
        case .plan where can.contains(.run):
            act("Run", .run) { await matter.run() }
        default:
            if let plan = matter.item.plan {
                Button("Open the plan") { frame.open(PlanPlace(mac: matter.mac.id, what: .plan(plan)), in: .goals) }.buttonStyle(.main)
            }
        }
    }

    private func act(_ title: String, _ can: Can? = nil, _ act: @escaping @MainActor () async -> Void) -> some View {
        Button { Task { await act() } } label: { FaceLabel(title, asks: can.map(matter.item.faceId.contains) ?? false) }.buttonStyle(.main)
    }

    private var missing: String {
        if matter.questions.count > 1 { return "Answer each of the \(matter.questions.count) questions." }
        return matter.takesWords ? (matter.questions.first?.options.isEmpty ?? true ? "Write your answer." : "Pick an answer or write your own.") : "Pick an answer."
    }

    /// The goal's review stop, when its stage waits because this one failed.
    private var stage: NeedsItem? {
        frame.desk.items.rows.first { $0.mac === matter.mac && $0.item.kind == .stage && $0.item.ref == matter.item.goal?.ref && matter.item.goal != nil }?.item
    }
}

/// A button's name, with Face ID's sign when it asks for it.
private struct FaceLabel: View {
    let title: String
    let asks: Bool

    init(_ title: String, asks: Bool) {
        self.title = title
        self.asks = asks
    }

    var body: some View {
        HStack(spacing: Space.related) {
            if asks { Glyph(.face, 20) }
            Text(title)
        }
    }
}

/// Side by side where there's room.
private struct Columns<First: View, Second: View>: View {
    @ViewBuilder let first: First
    @ViewBuilder let second: Second
    @Environment(\.isLow) private var isLow

    var body: some View {
        let layout = isLow ? AnyLayout(HStackLayout(alignment: .top, spacing: Space.section)) : AnyLayout(VStackLayout(alignment: .leading, spacing: Space.group))
        layout {
            VStack(alignment: .leading, spacing: Space.group) { first }.frame(maxWidth: .infinity, alignment: .leading)
            VStack(alignment: .leading, spacing: Space.group) { second }.frame(maxWidth: .infinity, alignment: .leading)
        }
    }
}

private struct Section<Content: View>: View {
    let title: String
    @ViewBuilder let content: Content

    init(_ title: String, @ViewBuilder content: () -> Content) {
        self.title = title
        self.content = content()
    }

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            Text(title).type(.bold).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
            content
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

private struct Prose: View {
    let text: String
    init(_ text: String) { self.text = text }
    var body: some View { Text(text).type(.body).foregroundStyle(Palette.prose).textSelection(.enabled) }
}

/// A text of the item's. One that was cut has the rest a tap away.
private struct LongText: View {
    let matter: Matter
    let field: String
    let text: String
    @State private var more = ""
    @State private var next: Int?
    @State private var isReading = false
    @State private var trouble: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            Prose(text + more)
            if matter.item.cut.contains(field), more.isEmpty || next != nil {
                if let trouble { Text(trouble).type(.meta).foregroundStyle(Tone.failed.colour).padding(.top, Space.related) }
                Button("Read the rest") { Task { await read() } }.buttonStyle(.words).padding(.leading, -Space.related).disabled(isReading)
            }
        }
    }

    private func read() async {
        isReading = true
        defer { isReading = false }
        do throws(MacError) {
            // Characters are Unicode scalars to the Mac.
            let part = try await matter.mac.read(.text(of: matter.item.key, field: field, from: next ?? text.unicodeScalars.count))
            more += part.text
            next = part.next
            trouble = nil
        } catch {
            trouble = error.why(on: matter.mac)
        }
    }
}

/// Each question with its options and room for other words.
private struct QuestionParts: View {
    let matter: Matter
    var typing: FocusState<Int?>.Binding
    let isInline: Bool

    var body: some View {
        let questions = matter.questions, isMany = questions.count > 1
        ForEach(questions.isEmpty ? [0] : Array(questions.indices), id: \.self) { place in
            let question = questions.indices.contains(place) ? questions[place] : nil
            VStack(alignment: .leading, spacing: Space.related) {
                if isMany, let question {
                    if let header = question.header, !header.isBlank { Text(header).type(.label).foregroundStyle(Palette.faint) }
                    Text(question.question).type(.bold).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                }
                let options = question?.options ?? []
                ForEach(options.indices, id: \.self) { option in
                    let about = options[option].description ?? ""
                    AnswerRow(title: options[option].label, about: about.isBlank ? nil : about, isChosen: matter.draft.picks[place]?.contains(option) == true) {
                        matter.choose(option, of: place)
                    }
                }
                .disabled(matter.isOff)
                if matter.takesWords {
                    HStack(alignment: .bottom, spacing: Space.related) {
                        WordsField(label: "Your own words", words: words(of: place)).focused(typing, equals: place)
                        if isInline, typing.wrappedValue == place, !isMany || matter.isReady {
                            Button("Send now") {
                                typing.wrappedValue = nil
                                Task { await matter.send() }
                            }
                            .buttonStyle(.main)
                            .frame(width: 128)
                            .disabled(matter.isOff || !matter.isReady)
                        }
                    }
                    .padding(.top, options.isEmpty ? 0 : Space.related)
                }
            }
        }
    }

    private func words(of place: Int) -> Binding<String> {
        Binding { matter.draft.words[place] ?? "" } set: { matter.write($0, for: place) }
    }
}

/// Opens what the design's task attached: a page in the browser, a file here.
private struct DesignLinks: View {
    let matter: Matter
    @State private var attached: Listing<Attachment>?
    @State private var file = AttachedFile()
    @Environment(\.openURL) private var openURL

    var body: some View {
        let designs = (attached?.rows ?? []).filter { $0.link != nil || $0.file != nil }
        VStack(alignment: .leading, spacing: Space.related) {
            ForEach(designs) { design in
                if let link = design.link {
                    Button { openURL(link) } label: { row(design, .open) }.buttonStyle(.plain).accessibilityHint("Opens in the browser")
                } else if let target = design.file {
                    Button { file.open(design, at: target, on: matter.mac) } label: { row(design, .go) }.buttonStyle(.plain)
                    if let trouble = file.trouble, trouble.of == design.id {
                        TroubleNotice(trouble.what) { file.open(design, at: target, on: matter.mac) }
                    }
                }
            }
            if designs.isEmpty { Prose(matter.item.text) }
        }
        .shows(file)
        .onAppear { if attached == nil, let ref = matter.item.ref { attached = matter.mac.attachments(of: ref) } }
    }

    private func row(_ design: Attachment, _ icon: Icon) -> some View {
        HStack(spacing: Space.item) {
            VStack(alignment: .leading, spacing: 0) {
                Text("Open the full design").type(.strong).foregroundStyle(Palette.link)
                Text(file.opening == design.id ? "Opening…" : design.title).type(.meta).foregroundStyle(Palette.faint)
            }
            .multilineTextAlignment(.leading)
            .frame(maxWidth: .infinity, alignment: .leading)
            Glyph(icon, 20).foregroundStyle(Palette.link)
        }
        .frame(minHeight: Size.button)
        .contentShape(.rect)
    }
}

/// The stages of a plan that's ready to run.
private struct PlanStages: View {
    let matter: Matter
    @State private var goal: Page<Goal>?

    var body: some View {
        let waves = goal?.value?.waves ?? []
        VStack(alignment: .leading, spacing: Space.group) {
            LongText(matter: matter, field: "text", text: matter.item.text)
            if let background = matter.item.background, !background.isBlank {
                Section("Background") { LongText(matter: matter, field: "background", text: background) }
            }
            if !waves.isEmpty {
                Section("Stages") {
                    ForEach(waves, id: \.wave) { wave in
                        BulletRow("\(wave.name ?? "Stage \(wave.wave)") · \(wave.total) \(wave.total == 1 ? "task" : "tasks")")
                    }
                }
            }
        }
        .onAppear { if goal == nil, let ref = matter.item.ref { goal = matter.mac.goal(ref) } }
    }
}

private struct BulletRow: View {
    let text: String
    let icon: Icon?

    init(_ text: String, icon: Icon? = nil) {
        self.text = text
        self.icon = icon
    }

    var body: some View {
        HStack(alignment: .top, spacing: Space.item) {
            if let icon {
                LineGlyph(icon, .body).foregroundStyle(Tone.done.colour)
            } else {
                Text(verbatim: " ").type(.body).hidden().frame(width: Size.icon).overlay { TaskPip(tone: .plain) }
            }
            Prose(text)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityValue(icon == .tick ? "Done" : "")
    }
}

/// One step of a to-do.
private struct StepRow: View {
    let number: Int
    let text: String

    var body: some View {
        HStack(alignment: .firstTextBaseline, spacing: Space.item) {
            Text(number, format: .number).type(.strong).foregroundStyle(Palette.faint).frame(minWidth: Size.icon, alignment: .leading)
            Prose(text)
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
    }
}
