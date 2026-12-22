import Foundation
import Observation

/// One thing that waits on the owner, what they've put together to answer it, and how far that got. It's the same one in
/// the list and on its own page.
@MainActor @Observable
final class Matter: Shown, @MainActor Identifiable {
    /// What was chosen and typed. It's kept until it's sent, whatever is closed meanwhile.
    struct Draft: Equatable {
        /// By the question's place, for those with several.
        var picks: [Int: Set<Int>] = [:]
        var words: [Int: String] = [:]
        /// Words an option took the place of. They're back when it's taken back.
        var aside: [Int: String] = [:]
        var note = ""
        var who = ""
    }

    let mac: MacStore
    private(set) var item: NeedsItem
    var draft: Draft {
        didSet {
            // What failed was about the words as they were.
            if draft != oldValue, let act = deed.failure?.act, [.send, .schedule, .sendBack, .waitOn].contains(act) { deed.forget() }
        }
    }
    let deed = Deed()
    private(set) var outcome: Outcome?
    private(set) var isPutOff: Bool
    /// The answer that was sent from here.
    private(set) var said: String?
    /// What `said` was put together from, when that was here.
    @ObservationIgnored private var sent: Draft?
    /// Counts the times events were missed, after which only another read tells whether it still waits.
    private(set) var missed = 0

    @ObservationIgnored private weak var desk: NeedsDesk?
    /// It ended while something was being asked. Which of the two it was shows in the Mac's answer.
    @ObservationIgnored private var gone: (how: String?, at: Date)?

    init(_ mac: MacStore, _ item: NeedsItem, desk: NeedsDesk, draft: Draft = Draft(), held: HeldAnswer? = nil) {
        self.mac = mac
        self.item = item
        self.desk = desk
        self.draft = draft
        isPutOff = item.later != nil
        if let held { show(held) }
        mac.show(self)
    }

    var id: String { "\(mac.id) \(item.id)" }
    /// Nothing can be sent now: it's on its way, or its Mac is lost.
    var isOff: Bool { deed.doing != nil || mac.isGone }
    var isWaiting: Bool { outcome == nil && !isPutOff }
    /// The answer waits for work hours, and can still be another one or go out now.
    var canTakeBack: Bool { outcome?.isHeld == true && mac.listsHeld }
    var canPutOff: Bool { outcome == nil && item.can.contains(.putOff) && item.putOffId != nil }

    // MARK: - What the Mac says

    func take(_ event: MacEvent) {
        switch event {
        case let .needs(item) where item.key == self.item.key:
            self.item = item
            guard deed.doing == nil else { return }
            isPutOff = item.later != nil
            // It waits again.
            if !isPutOff, outcome != nil { waitAgain() }
        case let .needsGone(key, how, at) where key == item.key:
            if deed.doing != nil { gone = (how, at ?? .now) } else { ended(how, at: at ?? .now) }
        case .reset:
            missed += 1
            if let outcome, outcome.segment != .waiting { desk?.forget(self) }
        default: break
        }
    }

    /// The Mac's list was read, and has it like this.
    func learn(_ item: NeedsItem) {
        guard outcome == nil || outcome?.isHeld == true, deed.doing == nil else { return }
        // It was taken back somewhere else.
        if outcome != nil { waitAgain() }
        self.item = item
        isPutOff = item.later != nil
    }

    /// The Mac holds an answer to it.
    func learn(_ item: NeedsItem, _ held: HeldAnswer) {
        guard outcome == nil || outcome?.isElsewhere == false, deed.doing == nil else { return }
        self.item = item
        isPutOff = false
        show(held)
    }

    /// The Mac doesn't hold an answer to it any more: it went out, or was taken back.
    func isNotHeld() async {
        guard outcome?.isHeld == true, deed.doing == nil, let desk else { return }
        do throws(MacError) {
            let item = try await desk.find(item.key, on: mac)
            guard outcome?.isHeld == true, deed.doing == nil else { return }
            if let item, let held = HeldAnswer(mac: mac, item: item) { learn(item, held) } else if let item { learn(item) } else { wentOut() }
        } catch {
            // The Mac was lost. Its lists are read again once it's back.
        }
    }

    private func show(_ held: HeldAnswer) {
        if said != held.said { sent = nil }
        said = held.said
        outcome = .scheduled(held.time)
    }

    private func waitAgain() {
        outcome = nil
        item.held = nil
        desk?.release(id)
    }

    func connected() {}
    func save() {}

    /// Asks whether it still waits, after events were missed.
    func check() async {
        guard outcome == nil, !isPutOff, deed.doing == nil, let desk else { return }
        do throws(MacError) {
            if let item = try await desk.find(item.key, on: mac) {
                if let held = HeldAnswer(mac: mac, item: item) { learn(item, held) } else { self.item = item }
            } else if deed.doing == nil { ended(nil) }
        } catch {
            // The Mac was lost again. It's asked once it's back.
        }
    }

    private func ended(_ how: String?, at time: Date = .now) {
        guard outcome == nil else { return }
        deed.forget()
        end(.elsewhere(how, on: mac.name, at: time))
    }

    private func end(_ outcome: Outcome) {
        self.outcome = outcome
        if !outcome.isElsewhere { draft = Draft() }
        desk?.ended(self)
    }

    // MARK: - Doing it

    private func ask<Value>(_ act: Act, _ action: Action<Value>, then: @escaping @MainActor (Matter, Value) -> Void) async {
        await deed.ask(act, action, of: mac) { [weak self] error in
            guard let self else { return true }
            defer { gone = nil }
            if case let .refused(refusal) = error, refusal.code == .alreadyHandled {
                if outcome?.isHeld == true { wentOut() } else { ended(gone?.how ?? refusal.text, at: gone?.at ?? .now) }
                return true
            }
            guard let gone else { return false }
            ended(gone.how, at: gone.at)
            return true
        } then: { [weak self] value in
            guard let self else { return }
            gone = nil
            // What can be undone is no more than a tap.
            ([.putOff, .bringBack, .notNeeded, .cantDo, .takeBack].contains(act) ? Haptic.press : .sent).play()
            then(self, value)
        }
    }

    private func finish<Value>(_ act: Act, _ action: Action<Value>, _ outcome: Outcome) async {
        await ask(act, action) { matter, _ in matter.end(outcome) }
    }

    private var ref: String { item.ref ?? "" }

    /// Sends the answer now, or when the Mac's work hours start.
    func send(_ when: AnswerWhen = .now) async {
        guard isReady else { return }
        await send(draft, answer, when)
    }

    private func send(_ draft: Draft, _ words: String, _ when: AnswerWhen) async {
        await ask(when == .now ? .send : .schedule, item.can.contains(.pick) ? pick(draft, when) : .answer(ref, for: item.key, words, when: when)) { matter, held in
            // Work hours may have started by now, and then it went.
            guard let until = held.heldUntil, let answer = HeldAnswer(mac: matter.mac, item: matter.item, said: words, until: until) else {
                matter.said = words
                matter.desk?.release(matter.id)
                return matter.end(.sent)
            }
            matter.show(answer)
            matter.sent = draft
            matter.desk?.hold(answer)
            matter.end(.scheduled(answer.time))
        }
    }

    private func pick(_ draft: Draft, _ when: AnswerWhen) -> Action<Held> {
        let other = questions.indices.map { place in draft.words[place].flatMap { $0.isBlank ? nil : $0.trimmingCharacters(in: .whitespacesAndNewlines) } }
        let picks = questions.indices.map { (draft.picks[$0] ?? []).sorted() }
        return .pick(ref, for: item.key, picks, other: other.contains { $0 != nil } ? other : nil, when: when)
    }

    /// Sends the held answer without waiting for work hours.
    func sendHeld() async {
        guard canTakeBack, let said else { return }
        await send(heldDraft, said, .now)
    }

    /// Takes the held answer back, as it was, to be another one. `then` is told once it waits on the owner again.
    func change(then: @escaping @MainActor () -> Void = {}) async {
        guard canTakeBack else { return }
        let draft = heldDraft
        await deed.ask(.takeBack, .takeBack(ref, for: item.key), of: mac) { [weak self] error in
            guard case let .refused(refusal) = error, [.conflict, .alreadyHandled].contains(refusal.code) else { return false }
            self?.wentOut()
            return true
        } then: { [weak self] (_: Done) in
            guard let self else { return }
            Haptic.press.play()
            self.draft = draft
            waitAgain()
            then()
        }
    }

    /// It was too late to do anything about it.
    private func wentOut() {
        outcome = .sent
        desk?.release(id)
    }

    private var heldDraft: Draft { sent ?? Draft(said ?? "", item.held, questions) }

    func approve() async { await finish(.approve, .approveDesign(ref, for: item.key), .approved) }

    func sendBack() async {
        await finish(.sendBack, .changeDesign(ref, for: item.key, note: draft.note.trimmingCharacters(in: .whitespacesAndNewlines)), .sentBack)
    }

    func markDone() async { await finish(.markDone, .did(ref, for: item.key), .done) }

    /// Closes it without doing it. `then` is told once it's off the list, when it can be opened again.
    func close(_ how: ClosedTodo.How, then: @escaping @MainActor (ClosedTodo) -> Void = { _ in }) async {
        let act = how == .cantDo ? Act.cantDo : .notNeeded
        let action = how == .cantDo ? Action.cantDo(ref, for: item.key) : .notNeeded(ref, for: item.key)
        guard mac.canReopen else { return await finish(act, action, .notNeeded) }
        await ask(act, action) { matter, _ in
            matter.outcome = .notNeeded
            matter.draft = Draft()
            let item = matter.item
            then(ClosedTodo(ref: item.ref ?? "", title: item.title, project: item.project ?? "", goal: item.goal, how: how, at: .now))
        }
    }

    func wait(until day: String) async {
        let who = draft.who.trimmingCharacters(in: .whitespacesAndNewlines)
        await finish(.waitOn, .stillWaiting(ref, for: item.key, note: who, until: day), .waiting(on: who))
    }

    func carryOn() async {
        guard let wave = item.wave else { return }
        await finish(.carryOn, .continueWave(ref, wave, for: item.key, face: item.faceId.contains(.continue)), .continued)
    }

    func tryAgain() async { await finish(.tryAgain, .tryAgain(ref), .tryingAgain) }

    /// Goes on with the goal, whose stage waits because this failed.
    func skip(for stage: NeedsItem) async {
        guard let goal = stage.ref, let wave = stage.wave else { return }
        await finish(.skip, .continueWave(goal, wave, for: stage.key, face: stage.faceId.contains(.continue)), .skipped)
    }

    func restart() async { await finish(.restart, .resume(ref, .fresh), .restarted) }
    func run() async { await ask(.run, .run(ref)) { matter, started in matter.end(.running(started.limitHint)) } }

    /// `then` is told once it's off the list.
    func putOff(_ until: PutOff, then: @escaping @MainActor () -> Void = {}) async {
        guard let id = item.putOffId else { return }
        await ask(.putOff, .putOff(id, until)) { matter, _ in
            matter.isPutOff = true
            then()
        }
    }

    func bringBack(then: @escaping @MainActor () -> Void = {}) async {
        guard let id = item.putOffId else { return }
        await ask(.bringBack, .bringBack(id)) { matter, _ in
            matter.isPutOff = false
            matter.item.later = nil
            then()
        }
    }

    // MARK: - The answer

    var questions: [NeedsItem.Ask.Question] { item.ask?.questions ?? [] }
    /// An older Mac's picker takes nothing but its own options.
    var takesWords: Bool { !Set(item.can).isDisjoint(with: [.answer, .pickWords]) }
    /// A picker that takes one choice takes an option or the owner's words, not both.
    private func takesOne(_ question: Int) -> Bool { item.can.contains(.pick) && questions.indices.contains(question) && !questions[question].multi }

    func choose(_ option: Int, of question: Int) {
        var draft = draft, picks = draft.picks[question] ?? []
        if picks.contains(option) { picks.remove(option) } else { picks = questions[question].multi ? picks.union([option]) : [option] }
        draft.picks[question] = picks.isEmpty ? nil : picks
        if takesOne(question) {
            if picks.isEmpty {
                draft.words[question] = draft.aside.removeValue(forKey: question)
            } else if let words = draft.words.removeValue(forKey: question), !words.isBlank {
                draft.aside[question] = words
            }
        }
        self.draft = draft
    }

    func write(_ words: String, for question: Int) {
        var draft = draft
        draft.words[question] = words
        if takesOne(question), !words.isBlank {
            draft.picks[question] = nil
            draft.aside[question] = nil
        }
        self.draft = draft
    }

    private func part(_ place: Int) -> String {
        let options = questions.indices.contains(place) ? questions[place].options : []
        let labels = (draft.picks[place] ?? []).sorted().filter(options.indices.contains).map { options[$0].label }.joined(separator: ", ")
        let words = (draft.words[place] ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        return [labels, takesWords ? words : ""].filter { !$0.isEmpty }.joined(separator: ". ")
    }

    /// Every part has an answer.
    var isReady: Bool { (questions.isEmpty ? [0] : Array(questions.indices)).allSatisfy { !part($0).isEmpty } }

    /// The answer in words. With several parts, each on its own line after what it's about.
    var answer: String {
        guard questions.count > 1 else { return part(0) }
        return questions.indices.map { place in
            "\(questions[place].about): \(part(place))"
        }.joined(separator: "\n")
    }

    /// `at 8:00 AM`, when an answer can wait until work hours start.
    var morning: String? {
        guard !Set(item.can).isDisjoint(with: [.answerLater, .pickLater]), let hours = mac.mac?.hours, hours.on, !hours.open else { return nil }
        return hours.nextOpen.flatMap { Hours.next($0) }
    }
}

extension Matter.Draft {
    /// What an answer was put together from. Words that match no option are the owner's own.
    init(_ said: String, _ held: NeedsItem.Held?, _ questions: [NeedsItem.Ask.Question]) {
        if let answers = held?.answers {
            for (place, picked) in answers.enumerated() where !picked.isEmpty { picks[place] = Set(picked) }
            for (place, words) in (held?.other ?? []).enumerated() { self.words[place] = words }
            return
        }
        guard questions.count > 1 else {
            read(said, questions.first, 0)
            return
        }
        // Each part is on its own line, after what it's about.
        var rest = said[...]
        for (place, question) in questions.enumerated() {
            guard rest.hasPrefix("\(question.about): ") else {
                (picks, words) = ([:], [0: said])
                return
            }
            rest = rest.dropFirst(question.about.count + 2)
            let end = questions.indices.contains(place + 1) ? rest.range(of: "\n\(questions[place + 1].about): ") : nil
            read(String(rest[..<(end?.lowerBound ?? rest.endIndex)]), question, place)
            rest = end.map { rest[$0.lowerBound...].dropFirst() } ?? ""
        }
    }

    private mutating func read(_ part: String, _ question: NeedsItem.Ask.Question?, _ place: Int) {
        let options = (question?.options ?? []).enumerated().sorted { $0.element.label.count > $1.element.label.count }
        var rest = part[...], picked: Set<Int> = []
        while let (option, one) = options.first(where: { !picked.contains($0.offset) && Self.leads($0.element.label, rest) }) {
            picked.insert(option)
            rest = rest.dropFirst(one.label.count)
            if question?.multi == true, rest.hasPrefix(", ") { rest = rest.dropFirst(2) } else { break }
        }
        if rest.isEmpty || rest.hasPrefix(". ") {
            picks[place] = picked.isEmpty ? nil : picked
            rest = rest.dropFirst(2)
            words[place] = rest.isEmpty ? nil : String(rest)
        } else {
            words[place] = part
        }
    }

    /// The label is there whole, not as the start of something longer.
    private static func leads(_ label: String, _ text: Substring) -> Bool {
        guard !label.isEmpty, text.hasPrefix(label) else { return false }
        let rest = text.dropFirst(label.count)
        return rest.isEmpty || rest.hasPrefix(", ") || rest.hasPrefix(". ")
    }
}

extension NeedsItem.Ask.Question {
    /// What its part of an answer is named after.
    var about: String { header.flatMap { $0.isEmpty ? nil : $0 } ?? question }
}

extension NeedsItem {
    /// What's asked, or what it's about.
    var headline: String { kind == .question && (ask?.questions.count ?? 0) < 2 ? text : title }

    /// The list answers it by itself: one question, one choice.
    var quickOptions: [Ask.Option] {
        guard kind == .question, let questions = ask?.questions, questions.count == 1, !questions[0].multi else { return [] }
        return questions[0].options
    }
}
