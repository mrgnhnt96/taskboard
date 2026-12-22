import SwiftUI

/// An idea: what research found, what it asks, and what to do with it.
struct IdeaPage: View {
    let place: IdeaPlace
    @Environment(Frame.self) private var frame
    @State private var model: IdeaModel?

    var body: some View {
        Group {
            if let model {
                IdeaContents(model: model)
            } else {
                // Its Mac was removed.
                WorkPage(head: nil, refresh: {}) {} content: {} actions: {}
            }
        }
        .onAppear { if model == nil, let mac = frame.macs[place.mac] { model = IdeaModel(place, on: mac, in: frame) } }
    }
}

private struct IdeaContents: View {
    @Bindable var model: IdeaModel
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isMoreOpen = false
    @FocusState private var isWriting: Bool

    var body: some View {
        let reading = model.reading, idea = model.page.value
        WorkPage(
            head: head(reading), refresh: model.refresh,
            more: reading?.hasMore == true ? { isMoreOpen = true } : nil,
            whileTyping: isWriting ? ("Send", model.mac.isGone || model.busy != nil, { act(.answer) }) : nil
        ) {
            if reading?.stage == .researching || reading?.stage == .planning { GoalThread(segments: [.running], tone: .working) }
        } content: {
            LazyVStack(alignment: .leading, spacing: Space.group) {
                if let idea, let reading {
                    contents(idea, reading)
                } else if !model.isGone {
                    SkeletonLines(widths: [1, 0.92, 0.7])
                }
            }
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.group)
        } actions: {
            actions(reading)
        }
        .animation(.move.still(reduceMotion), value: reading?.stage)
        .animation(.move.still(reduceMotion), value: reading?.question)
        .onChange(of: idea) { model.ideaChanged() }
        .onChange(of: reading?.question) { _, next in
            isWriting = false
            if let next { AccessibilityNotification.Announcement(next.text).post() }
        }
        .sheet(isPresented: $isMoreOpen) { IdeaMore(model: model) }
    }

    private func act(_ act: IdeaAct) { Task { await model.act(act) } }

    private func head(_ reading: IdeaReading?) -> WorkHead? {
        if model.isGone { return WorkHead(icon: .ideas, state: "No longer there", tone: .plain, title: "This idea was deleted", bar: "", about: model.mac.name) }
        guard let reading, let idea = model.page.value else { return nil }
        let about = [idea.ref, idea.project, frame.name(of: model.mac)].compactMap(\.self).joined(separator: " · ")
        let detail = idea.detail?.trimmed ?? ""
        return WorkHead(
            icon: reading.look.icon, state: reading.look.word ?? "", tone: reading.look.tone,
            title: idea.title, detail: detail.isEmpty ? nil : detail, about: about
        )
    }

    // MARK: - What it says

    @ViewBuilder private func contents(_ idea: Idea, _ reading: IdeaReading) -> some View {
        if reading.stage == .stopped, let error = idea.error {
            WorkSection("Why it stopped") { Text(error).type(.body).foregroundStyle(Palette.prose) }
        }
        if let round = idea.report, let report = round.report {
            if round.stale, reading.hasMore, reading.stage != .stopped {
                Notice("The code has changed since this report.", tone: .idle, icon: .clock) {
                    Button("Research again") { act(.research) }.disabled(model.mac.isGone || model.busy != nil)
                }
                .buttonStyle(.words)
                .accessibilityElement(children: .contain)
            }
            let blocks = report.blocks ?? [], parts = ReportParts(report)
            if parts.gist != nil || !parts.facts.isEmpty {
                VStack(alignment: .leading, spacing: Space.item) {
                    if let gist = parts.gist { Text(gist).type(.title).fontWeight(.medium).foregroundStyle(Palette.text) }
                    if !parts.facts.isEmpty { Facts(facts: parts.facts) }
                }
            }
            questions(reading)
            ForEach(Array(blocks.enumerated()), id: \.offset) { if case let .compare(lean, options) = $1 { Ways(lean: lean, options: options) } }
            ForEach(Array(blocks.enumerated()), id: \.offset) { if case let .flow(steps) = $1 { Flow(steps: steps) } }
            ForEach(Array(blocks.enumerated()), id: \.offset) { if case let .points(title, items) = $1 { Points(title: title, items: items) } }
            ForEach(Array(blocks.enumerated()), id: \.offset) { if case let .code(items) = $1 { Code(items: items) } }
        }
    }

    @ViewBuilder private func questions(_ reading: IdeaReading) -> some View {
        if !reading.answered.isEmpty || reading.question != nil {
            VStack(alignment: .leading, spacing: Space.item) {
                ForEach(Array(reading.answered.enumerated()), id: \.offset) { _, one in
                    HStack(alignment: .top, spacing: Space.item) {
                        LineGlyph(.tick, .meta).foregroundStyle(Tone.done.colour)
                        VStack(alignment: .leading, spacing: 0) {
                            Text(one.question).type(.meta).foregroundStyle(Palette.faint)
                            Text(one.answer).type(.strong).foregroundStyle(Palette.text)
                        }
                    }
                    .padding(.vertical, Space.related)
                    .accessibilityElement(children: .combine)
                }
                if let question = reading.question { open(question).id(question.id).transition(.rise(reduceMotion)) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
    }

    @ViewBuilder private func open(_ question: IdeaReading.Question) -> some View {
        VStack(alignment: .leading, spacing: Space.item) {
            Text(question.text).type(.bold).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
            if question.choices.isEmpty {
                VStack(alignment: .leading, spacing: Space.related) {
                    Text("Your answer").type(.metaStrong).foregroundStyle(Palette.text).accessibilityHidden(true)
                    TextField("", text: $model.answer, axis: .vertical)
                        .type(.body)
                        .foregroundStyle(Palette.text)
                        .focused($isWriting)
                        .padding(.horizontal, Space.gutter)
                        .padding(.vertical, Space.item)
                        .frame(minHeight: Size.button)
                        .background(Palette.raised, in: .rect(cornerRadius: Radius.control))
                        .overlay {
                            RoundedRectangle(cornerRadius: Radius.control)
                                .strokeBorder(isWriting ? Palette.link : Palette.outline, lineWidth: isWriting ? 2 : 1)
                        }
                        .contentShape(.rect)
                        .onTapGesture { isWriting = true }
                        .accessibilityLabel("Your answer")
                }
            } else {
                VStack(spacing: Space.related) {
                    ForEach(question.choices, id: \.self) { choice in
                        AnswerRow(title: choice, isChosen: model.answer == choice) { model.answer = choice }
                    }
                }
                .disabled(model.busy != nil)
            }
            if model.isMissing {
                Text(question.choices.isEmpty ? "Write an answer first" : "Choose an answer first").type(.metaStrong).foregroundStyle(Tone.failed.colour)
                    .onAppear { AccessibilityNotification.Announcement(question.choices.isEmpty ? "Write an answer first" : "Choose an answer first").post() }
            }
        }
    }

    // MARK: - What to do with it

    @ViewBuilder private func actions(_ reading: IdeaReading?) -> some View {
        let isOff = model.mac.isGone
        if let reading, isOff || !reading.buttons.isEmpty || model.failure != nil {
            if isOff {
                MacNotice(mac: model.mac)
            } else if let failure = model.failure {
                Notice(failure.words, tone: .failed, icon: .stop) {
                    Button(failure.again) { act(failure.act) }.disabled(model.busy != nil)
                }
                .buttonStyle(.words)
                .accessibilityElement(children: .contain)
            }
            if !reading.buttons.isEmpty {
                ButtonRow {
                    ForEach(reading.buttons, id: \.label) { button in
                        let isRead = if case .openPlan = button.act { true } else { false }
                        Button(button.label) { act(button.act) }
                            .buttonStyle(button.isMain ? .main : .quiet)
                            .disabled((isOff && !isRead) || model.busy != nil)
                    }
                }
                .frame(maxWidth: Size.bar)
                .frame(maxWidth: .infinity, alignment: isLow ? .trailing : .center)
            }
        }
    }
}

/// Looking into it again, or putting it by.
private struct IdeaMore: View {
    let model: IdeaModel
    @Environment(\.dismiss) private var dismiss
    @State private var isDropping = false

    var body: some View {
        if isDropping {
            // Nothing on this iPhone brings a dropped idea back.
            SheetFrame("Drop this idea?", back: { isDropping = false }) {
                Choice(icon: .bin, title: "Drop it", isGrave: true) { act(.drop) }
                Choice(icon: .back, title: "Keep it") { dismiss() }
            }
        } else {
            SheetFrame("Idea") {
                Group {
                    if model.page.value?.report != nil { Choice(icon: .again, title: "Research again") { act(.research) } }
                    Choice(icon: .clock, title: "Shelve it") { act(.shelve) }
                    Choice(icon: .bin, title: "Drop it", isGrave: true) { isDropping = true }
                }
                .disabled(model.mac.isGone || model.busy != nil)
            }
        }
    }

    private func act(_ act: IdeaAct) {
        dismiss()
        Task { await model.act(act) }
    }
}

// MARK: - The parts of a report

/// The headline of a report and its few facts. Old reports have only a verdict and why.
struct ReportParts: Equatable {
    struct Fact: Equatable {
        var icon: Icon?
        var words: String
    }

    var gist: String?
    var facts: [Fact] = []

    init(_ report: IdeaRound.Report) {
        var fit = report.verdict, size: String?, risk: String?
        gist = report.why
        for block in report.blocks ?? [] {
            if case let .gist(text) = block { gist = text }
            if case let .scorecard(one, two, three) = block { (fit, size, risk) = (one, two, three) }
        }
        switch fit {
        case "fits": facts.append(Fact(icon: .tick, words: "Fits"))
        case "partly": facts.append(Fact(icon: .question, words: "Partly fits"))
        case "doesnt_fit": facts.append(Fact(icon: .no, words: "Doesn’t fit"))
        default: break
        }
        if let size = ["s": "Small", "m": "Medium", "l": "Large"][size ?? ""] { facts.append(Fact(words: "\(size) size")) }
        if let risk = ["low": "Low", "medium": "Medium", "high": "High"][risk ?? ""] { facts.append(Fact(words: "\(risk) risk")) }
    }
}

private struct Facts: View {
    let facts: [ReportParts.Fact]

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack(spacing: Space.gutter) { rows }
            VStack(alignment: .leading, spacing: Space.related) { rows }
        }
        .accessibilityElement(children: .combine)
    }

    private var rows: some View {
        ForEach(facts, id: \.words) { fact in
            HStack(spacing: Space.related) {
                if let icon = fact.icon { Glyph(icon, 20).foregroundStyle(Palette.text) }
                Text(fact.words).type(.metaStrong).foregroundStyle(Palette.text)
            }
        }
    }
}

private struct Ways: View {
    let lean: String?
    let options: [IdeaBlock.Choice]

    var body: some View {
        WorkSection("Ways to do it") {
            VStack(alignment: .leading, spacing: Space.gutter) {
                ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                    VStack(alignment: .leading, spacing: Space.inside) {
                        HStack(alignment: .firstTextBaseline, spacing: Space.item) {
                            Text(option.name).type(.strong).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
                            if option.name == lean {
                                HStack(spacing: Space.inside) {
                                    LineGlyph(.tick, .metaStrong)
                                    Text("Suggested").type(.metaStrong)
                                }
                                .foregroundStyle(Tone.done.colour)
                            }
                        }
                        lines(option.pros, .plus, says: "For")
                        lines(option.cons, .minus, says: "Against")
                    }
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }

    private func lines(_ words: [String], _ icon: Icon, says: String) -> some View {
        ForEach(Array(words.enumerated()), id: \.offset) { _, line in
            HStack(alignment: .top, spacing: Space.related) {
                LineGlyph(icon, .meta).foregroundStyle(Palette.faint)
                Text(line).type(.meta).foregroundStyle(Palette.prose).accessibilityLabel("\(says): \(line)")
            }
        }
    }
}

private struct Flow: View {
    let steps: [IdeaBlock.Step]

    var body: some View {
        WorkSection("How it would work") {
            ForEach(Array(steps.enumerated()), id: \.offset) { place, step in
                HStack(alignment: .top, spacing: Space.item) {
                    ZStack {
                        if step.new == true {
                            LineGlyph(.add, .body).foregroundStyle(Palette.faint)
                        } else {
                            Text(" ").type(.body).frame(width: Size.icon).overlay { Circle().fill(Palette.outline).frame(width: 8, height: 8) }
                        }
                    }
                    .frame(width: Size.icon)
                    HStack(alignment: .firstTextBaseline, spacing: Space.related) {
                        Text(step.name).type(.body).foregroundStyle(Palette.prose)
                        if step.new == true { Text("New").type(.metaStrong).foregroundStyle(Palette.faint) }
                    }
                }
                .accessibilityElement(children: .combine)
                if place < steps.count - 1 { Palette.divider.frame(width: 2, height: 16).padding(.leading, 11) }
            }
        }
    }
}

private struct Points: View {
    let title: String?
    let items: [IdeaBlock.Point]

    var body: some View {
        WorkSection(title?.trimmed.isEmpty == false ? title! : "Watch out") {
            ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                if let detail = item.detail?.trimmed, !detail.isEmpty {
                    OpeningRow(title: item.short) {} more: {
                        Text(detail).type(.meta).foregroundStyle(Palette.faint).frame(maxWidth: .infinity, alignment: .leading)
                    }
                } else {
                    Text(item.short).type(.body).foregroundStyle(Palette.prose).padding(.vertical, Space.related).frame(minHeight: Size.hit, alignment: .leading)
                }
            }
        }
    }
}

private struct Code: View {
    let items: [IdeaBlock.Place]

    var body: some View {
        WorkSection("Code it touches") {
            VStack(alignment: .leading, spacing: Space.item) {
                ForEach(Array(items.enumerated()), id: \.offset) { _, item in
                    VStack(alignment: .leading, spacing: 0) {
                        Text(item.what).type(.body).foregroundStyle(Palette.prose)
                        Text(item.file).type(.ref).foregroundStyle(Palette.faint)
                    }
                    .accessibilityElement(children: .combine)
                }
            }
        }
    }
}
