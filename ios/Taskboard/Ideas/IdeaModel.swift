import Foundation
import Observation

/// One idea, with its report and what the owner answers.
@MainActor @Observable
final class IdeaModel {
    struct Failure: Equatable {
        var words: String
        var again: String
        var act: IdeaAct
    }

    let mac: MacStore
    let place: IdeaPlace
    let page: Page<Idea>
    /// The goal it became.
    private(set) var goal: Page<Goal>?
    private(set) var busy: IdeaAct?
    private(set) var failure: Failure?
    /// Sending was tried without an answer.
    private(set) var isMissing = false

    @ObservationIgnored private weak var frame: Frame?
    @ObservationIgnored private var goalRef: String?
    /// What the Mac may have done already, as its answer got lost. The same again can't do it twice.
    @ObservationIgnored private var kept: [Step: Action<Done>] = [:]

    private enum Step: Hashable {
        case answer(AskPlace, String)
        case plan, research, shelve, drop
    }

    init(_ place: IdeaPlace, on mac: MacStore, in frame: Frame) {
        self.place = place
        self.mac = mac
        self.frame = frame
        page = mac.idea(place.ref)
        ideaChanged()
    }

    var reading: IdeaReading? {
        page.value.map { IdeaReading($0, goal: goal?.value?.row, hasDraft: !answer.trimmed.isEmpty) }
    }

    /// The Mac doesn't have it any more.
    var isGone: Bool {
        guard page.value == nil, case let .refused(refusal) = page.trouble else { return false }
        return refusal.status == 404
    }

    /// The answer to the question that's open, before it's sent.
    var answer: String {
        get { ask.flatMap { frame?.drafts[$0] } ?? "" }
        set {
            guard let ask else { return }
            frame?.drafts[ask] = newValue
            isMissing = false
        }
    }

    private var ask: AskPlace? {
        guard let idea = page.value, let round = idea.report, let question = IdeaReading(idea).question else { return nil }
        return AskPlace(idea: place, round: round.id, question: question.id)
    }

    func ideaChanged() {
        // Its goal can be dropped, and the idea planned again into another.
        guard let idea = page.value, idea.goal != goalRef else { return }
        goalRef = idea.goal
        goal = idea.goal.map { mac.goal($0) }
    }

    func refresh() async {
        await page.refresh()
        await goal?.refresh()
    }

    // MARK: - Doing

    func act(_ act: IdeaAct) async {
        guard busy == nil else { return }
        if case let .openPlan(ref) = act {
            if let frame { frame.open(PlanPlace(mac: mac.id, what: .goal(ref)), in: frame.tab) }
            return
        }
        let words = answer.trimmed
        if act == .answer, words.isEmpty {
            isMissing = true
            Haptic.refused.play()
            return
        }
        busy = act
        failure = nil
        isMissing = false
        defer { busy = nil }
        do throws(MacError) {
            if act == .answer || act == .plan, let ask, !words.isEmpty {
                try await send(.answer(ask, words))
                frame?.drafts[ask] = ""
            }
            switch act {
            case .plan: try await send(.plan)
            case .research: try await send(.research)
            case .shelve: try await send(.shelve)
            case .drop: try await send(.drop)
            case .answer, .openPlan: break
            }
            Haptic.sent.play()
            if act == .shelve || act == .drop { return left(act) }
            await page.refresh()
        } catch {
            guard let why = error.words(on: mac.name) else { return }
            let (what, again) = switch act {
            case .answer: ("Not sent.", "Send again")
            case .research: ("Not started.", "Try again")
            case .shelve: ("Not shelved.", "Try again")
            case .drop: ("Not dropped.", "Try again")
            case .plan, .openPlan: ("Not planned.", "Plan again")
            }
            failure = Failure(words: "\(what) \(why)", again: again, act: act)
            Haptic.refused.play()
            // It may have been answered or planned from somewhere else.
            if case .refused = error { await page.refresh() }
        }
    }

    private func send(_ step: Step) async throws(MacError) {
        let action = kept[step] ?? action(step)
        do throws(MacError) {
            _ = try await mac.perform(action)
            kept[step] = nil
        } catch {
            kept[step] = error == .lost ? action : nil
            throw error
        }
    }

    private func action(_ step: Step) -> Action<Done> {
        switch step {
        case let .answer(ask, words): .answerIdea(place.ref, round: ask.round, question: ask.question, words)
        case .plan: .planIdea(place.ref)
        case .research: .digIdea(place.ref)
        case .shelve: .shelveIdea(place.ref)
        case .drop: .dropIdea(place.ref)
        }
    }

    /// It's out of the list, so its page closes. A phone can't take this back, so nothing offers to.
    private func left(_ act: IdeaAct) {
        guard let frame else { return }
        frame.drafts.dropAnswers(to: place)
        frame.offer(Undo(text: "\((page.value?.title ?? place.ref).quoted) \(act == .drop ? "dropped" : "shelved")"))
        frame.pop()
    }
}
