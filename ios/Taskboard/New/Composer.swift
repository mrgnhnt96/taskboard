import Foundation
import Observation

/// Writes one new thing: its words, typed or said, where it goes, and sending it.
@MainActor @Observable
final class Composer: Identifiable {
    enum Field: Hashable { case words, detail }

    enum Sheet: Identifiable {
        case kinds, projects
        /// Leaving with something written.
        case keep
        /// The kind it's changing to has a draft of its own.
        case clash(Bringing)
        /// The backlog already has what a task is about.
        case match([Refusal.Match])

        var id: Int {
            switch self {
            case .kinds: 0
            case .projects: 1
            case .keep: 2
            case .clash: 3
            case .match: 4
            }
        }
    }

    /// Words on their way into another form.
    struct Bringing {
        var thing: NewThing
        var draft: Draft
        /// The form they leave, which is emptied.
        var from: NewThing?
    }

    /// A project, and the Mac it's on.
    struct Home: Identifiable {
        var mac: MacStore
        var project: String
        /// It has a checkout there, so agents can work on it.
        var canRun: Bool
        var id: String { "\(mac.id) \(project)" }
    }

    enum How: Equatable {
        case main
        /// A task that isn't started.
        case save
        /// A task that's started although the backlog has something like it.
        case anew
    }

    struct Failure: Equatable {
        var words: String
        /// What sending it again is called.
        var again: String
        var how: How
    }

    private struct Hearing {
        var field: Field
        var before: String
        var after: String
        /// What the field holds now, all of it put there by this.
        var wrote: String
    }

    let id = UUID()
    private(set) var thing: NewThing
    var sheet: Sheet?
    /// Sending was tried without any words.
    private(set) var isMissing = false
    private(set) var failure: Failure?
    private(set) var isSending = false
    /// It's sent or left: the form closes.
    private(set) var isOver = false

    /// Where new words go: the field used last, and what's selected in it.
    private(set) var field = Field.words
    private(set) var cursor: Range<Int>?
    /// Counts the times dictation moved the cursor, for the field to follow.
    private(set) var moves = 0

    private(set) var isListening = false
    private(set) var listenTrouble: ListenError?
    private(set) var levels = Composer.silence
    private var hearing: Hearing?

    let projects = Together<Project>({ $0.projects() }) { $0.name < $1.name }

    /// The plan whose page is open under the form.
    @ObservationIgnored var over: PlanPlace?
    @ObservationIgnored private weak var frame: Frame?
    private let drafts: Drafts
    @ObservationIgnored private let listener: any Listener
    /// What was sent when its answer got lost. The same again can't do it twice.
    @ObservationIgnored private var kept: (draft: Draft, how: How, send: Attempt)?

    private typealias Attempt = @MainActor () async throws(MacError) -> Outcome
    private enum Outcome { case plan(Int), idea(String, isDug: Bool, trouble: String?), task(String, isStarted: Bool), issue(String) }

    static let silence = [Double](repeating: 0, count: 40)

    init(_ thing: NewThing, in frame: Frame) {
        self.thing = thing
        self.frame = frame
        drafts = frame.drafts
        listener = frame.makeListener()
        projects.follow(frame.shown)
    }

    /// Opens a form with words that are written already.
    convenience init(_ bringing: Bringing, in frame: Frame) {
        self.init(bringing.thing, in: frame)
        bring(bringing)
    }

    // MARK: - The draft

    private(set) var draft: Draft {
        get { drafts[thing] }
        set { drafts[thing] = newValue }
    }

    func text(_ field: Field) -> String { field == .words ? draft.words : draft.detail }

    private func put(_ text: String, in field: Field) {
        if field == .words { draft.words = text } else { draft.detail = text }
        isMissing = false
    }

    /// The owner typed.
    func type(_ text: String, in field: Field) {
        let old = self.text(field)
        guard text != old else { return }
        put(text, in: field)
        failure = nil
        guard isListening else { return }
        // What was heard so far stays, and what comes next goes in where they typed.
        let end = text.count - zip(old.reversed(), text.reversed()).prefix { $0 == $1 }.count
        hear(at: end..<end, of: field)
    }

    /// The owner moved the cursor, or went to another field.
    func moved(to range: Range<Int>?, in field: Field) {
        if isListening {
            // Within a field, its cursor moves by itself while words come in.
            guard field != self.field else { return }
            return hear(at: range ?? text(field).count..<text(field).count, of: field)
        }
        self.field = field
        cursor = range
    }

    func setRun(_ run: Bool) { draft.run = run }
    func setDig(_ dig: Bool) { draft.dig = dig }
    func setKind(_ kind: IssueRow.Kind) { draft.kind = kind }

    // MARK: - Where it goes

    var homes: [Home] {
        projects.rows.map { Home(mac: $0.mac, project: $0.item.name, canRun: $0.item.canRun) }.filter { thing != .goal || $0.canRun }
    }

    /// The chosen one, or the one used last, or else the first there is.
    var home: Home? {
        let homes = homes
        if let mac = draft.mac, let project = draft.project {
            if let one = homes.first(where: { $0.mac.id == mac && $0.project == project }) { return one }
            // Its Mac hasn't said yet what it has.
            if projects.isUnknown || projects.hasMore, let store = frame?.macs[mac] { return Home(mac: store, project: project, canRun: true) }
        }
        let last = drafts.place
        return homes.first { $0.mac.id == last?.mac && $0.project == last?.project } ?? homes.first(where: \.canRun) ?? homes.first
    }

    func choose(_ home: Home) {
        // Another project's plan can't be tried again: this is a new one.
        if draft.retries != nil, home.id != self.home?.id { draft.retries = nil }
        draft.mac = home.mac.id
        draft.project = home.project
        failure = nil
        sheet = nil
    }

    // MARK: - Its kind

    func change(to new: NewThing) {
        guard new != thing else { return sheet = nil }
        guard draft.hasWords else { return turn(to: new) }
        var draft = draft
        (draft.words, draft.detail) = draft.carried(from: thing, to: new)
        draft.retries = nil
        bring(Bringing(thing: new, draft: draft, from: thing))
    }

    private func bring(_ words: Bringing) {
        if drafts[words.thing].hasWords { return sheet = .clash(words) }
        settle(words, adding: false)
    }

    /// Two drafts of one kind: one after the other, or the new one alone.
    func settle(_ words: Bringing, adding: Bool) {
        var target = drafts[words.thing]
        if !adding {
            let kind = target.kind
            target = words.draft
            target.kind = kind
        } else if words.thing == .goal {
            target.words = Draft.mix(target.words, words.draft.words)
        } else if target.words.trimmed.isEmpty {
            target.words = words.draft.words
            target.detail = Draft.mix(target.detail, words.draft.detail)
        } else {
            target.detail = Draft.mix(target.detail, words.draft.words, words.draft.detail)
        }
        if let from = words.from { drafts[from].clear() }
        drafts[words.thing] = target
        turn(to: words.thing)
    }

    private func turn(to new: NewThing) {
        stopListening()
        thing = new
        field = .words
        cursor = nil
        failure = nil
        isMissing = false
        sheet = nil
    }

    // MARK: - Leaving

    func leave() {
        stopListening()
        if draft.hasWords { sheet = .keep } else { close() }
    }

    func keepDraft() { close() }

    func deleteDraft() {
        draft.clear()
        close()
    }

    private func close() {
        stopListening()
        sheet = nil
        isOver = true
        if frame?.composing === self { frame?.composing = nil }
    }

    // MARK: - Dictation

    func listen() async {
        guard !isListening else { return }
        listenTrouble = nil
        isListening = true
        let end = text(field).count
        hear(at: cursor ?? end..<end, of: field)
        do throws(ListenError) {
            try await listener.start { [weak self] in self?.heard($0) }
            // It was stopped while iOS asked for permission.
            if !isListening { listener.stop() }
        } catch {
            listenTrouble = isListening ? error : nil
            stopListening()
        }
    }

    func stopListening() {
        guard isListening else { return }
        isListening = false
        listener.stop()
        if let hearing { cursor = hearing.before.count..<hearing.before.count }
        hearing = nil
        levels = Self.silence
    }

    private func hear(at range: Range<Int>, of field: Field) {
        let text = text(field), range = range.clamped(to: 0..<text.count + 1)
        let start = min(range.lowerBound, text.count), end = min(max(range.upperBound, start), text.count)
        hearing = Hearing(field: field, before: String(text.prefix(start)), after: String(text.dropFirst(end)), wrote: text)
        self.field = field
        cursor = start..<start
        listener.again()
    }

    private func heard(_ heard: Heard) {
        guard isListening, let now = hearing else { return }
        switch heard {
        case let .level(level): levels = levels.dropFirst() + [level]
        case let .words(words):
            let (text, place) = Self.join(now.before, words, now.after)
            put(text, in: now.field)
            hearing?.wrote = text
            cursor = place..<place
            moves += 1
        case .kept:
            guard let place = cursor?.lowerBound else { return }
            hearing = Hearing(
                field: now.field, before: String(now.wrote.prefix(place)), after: String(now.wrote.dropFirst(place)), wrote: now.wrote
            )
        case .ended:
            let place = cursor
            stopListening()
            cursor = place
        }
    }

    /// Puts words in, with a space where one is missing. `place` is right after them.
    static func join(_ before: String, _ words: String, _ after: String) -> (text: String, place: Int) {
        let start = before + (before.last.map(\.isWhitespace) ?? true ? "" : " ") + words
        let needsSpace = after.first.map { !$0.isWhitespace && !".,!?".contains($0) } ?? false
        return (start + (needsSpace ? " " : "") + after, start.count)
    }

    // MARK: - Sending

    /// A task can only start where its project has a checkout.
    var canStart: Bool { home?.canRun ?? true }
    var needsFace: Bool { thing == .task ? canStart : thing == .goal && draft.run }

    var sendLabel: String {
        switch thing {
        case .goal: draft.run ? "Plan and run" : "Plan"
        case .task: canStart ? "Start now" : "Save"
        case .idea: draft.dig ? "Save and research" : "Save"
        case .issue: "Add"
        }
    }

    func send(_ how: How = .main) async {
        guard !isSending else { return }
        stopListening()
        sheet = nil
        guard !draft.words.trimmed.isEmpty else {
            isMissing = true
            return Haptic.refused.play()
        }
        guard let home else { return }
        let how = how == .main && thing == .task && !canStart ? .save : how
        isSending = true
        failure = nil
        defer { isSending = false }
        let send = if let kept, kept.draft == draft, kept.how == how { kept.send } else { attempt(how, at: home) }
        do throws(MacError) {
            finish(try await send(), at: home)
        } catch {
            kept = error == .lost ? (draft, how, send) : nil
            failed(error, how, at: home)
        }
    }

    /// Starts what the backlog has instead of a new task.
    func start(_ match: Refusal.Match) async {
        guard !isSending, let home else { return }
        sheet = nil
        isSending = true
        failure = nil
        defer { isSending = false }
        do throws(MacError) {
            let ref = try await home.mac.perform(.promote(match.ref)).ref
            finish(.task(ref, isStarted: true), at: home, named: match.title)
        } catch {
            failed(error, .main, at: home)
        }
    }

    private func attempt(_ how: How, at home: Home) -> Attempt {
        let draft = draft, words = draft.words.trimmed, detail = draft.detail.trimmed.isEmpty ? nil : draft.detail.trimmed, mac = home.mac
        switch thing {
        case .goal:
            let action: Action<Planned> = draft.retries.map { .retryPlan($0, words: words, run: draft.run) }
                ?? .planGoal(words, project: home.project, run: draft.run)
            return { () async throws(MacError) in .plan(try await mac.perform(action).plan.id) }
        case .task:
            let starts = how != .save
            let action = Action<Made>.newTask(words, detail: detail, project: home.project, goal: nil, start: starts, notBacklog: how == .anew ? true : nil)
            return { () async throws(MacError) in
                .task(try await mac.perform(action).ref, isStarted: starts)
            }
        case .idea:
            let action = Action<Made>.newIdea(words, detail: detail, project: home.project)
            return { () async throws(MacError) in
                let ref = try await mac.perform(action).ref
                guard draft.dig else { return .idea(ref, isDug: false, trouble: nil) }
                // The idea is safe on the Mac by now, so that's what's said, whatever becomes of the research.
                do throws(MacError) {
                    _ = try await mac.perform(.digIdea(ref, focus: nil, web: nil))
                    return .idea(ref, isDug: true, trouble: nil)
                } catch {
                    return .idea(ref, isDug: false, trouble: error.words(on: mac.name) ?? "It isn’t being researched.")
                }
            }
        case .issue:
            let action = Action<Made>.newIssue(words, kind: draft.kind, project: home.project, detail: detail)
            return { () async throws(MacError) in
                .issue(try await mac.perform(action).ref)
            }
        }
    }

    private func finish(_ outcome: Outcome, at home: Home, named name: String? = nil) {
        let words = (name ?? draft.words).quoted, frame = frame
        kept = nil
        draft.clear()
        draft.mac = home.mac.id
        draft.project = home.project
        Haptic.sent.play()
        close()
        switch outcome {
        case let .plan(plan):
            let place = PlanPlace(mac: home.mac.id, what: .plan(plan))
            if place != over { frame?.open(place, in: .goals) }
        case let .idea(ref, isDug, trouble):
            let end = trouble.map { ". \($0)" } ?? (isDug ? ". Claude is researching it." : "")
            frame?.offer(Undo(text: "\(words) saved\(end)", verb: "Open") { frame?.open(IdeaPlace(mac: home.mac.id, ref: ref), in: .ideas) })
        case let .task(ref, isStarted):
            let text = isStarted ? "\(words) started on \(home.mac.name)" : "\(words) saved in \(home.project)"
            frame?.offer(Undo(text: text, verb: "Open") { frame?.open(WorkPlace(home.mac, .task(ref)), in: .goals) })
        case let .issue(ref):
            frame?.offer(Undo(text: "\(words) added to \(home.project)’s backlog", verb: "Open") {
                frame?.open(WorkPlace(home.mac, .issue(ref)), in: .ideas)
            })
        }
    }

    private func failed(_ error: MacError, _ how: How, at home: Home) {
        if case let .refused(refusal) = error {
            if refusal.code == .backlogMatch, !refusal.matches.isEmpty { return sheet = .match(refusal.matches) }
            // The plan this was to try again is gone or under way: the next try makes a new one.
            if draft.retries != nil, [.conflict, .notFound].contains(refusal.code) { draft.retries = nil }
        }
        guard let why = error.words(on: home.mac.name) else { return }
        let (what, again) = switch thing {
        case .goal: ("Not sent.", "Send again")
        case .task: how == .save ? ("Not saved.", "Save again") : ("Not started.", "Start again")
        case .idea: ("Not saved.", "Save again")
        case .issue: ("Not added.", "Add again")
        }
        failure = Failure(words: "\(what) \(why)", again: again, how: how)
        Haptic.refused.play()
    }
}
