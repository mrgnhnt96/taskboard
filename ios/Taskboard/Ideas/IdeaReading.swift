import Foundation

struct IdeaPlace: Hashable {
    var mac: String
    var ref: String
}

/// Something the owner can do with an idea.
enum IdeaAct: Equatable {
    /// Send the answer to the question that's open.
    case answer
    /// Plan it into a goal, with an answer that's still unsent.
    case plan
    case research, shelve, drop
    case openPlan(String)
}

/// An idea as its page shows it, out of what the Mac says of it and of the goal it became.
struct IdeaReading: Equatable {
    enum Stage: Equatable { case new, researching, stopped, asking, reported, planning, ready, planned, shelved, dropped }

    struct Button: Equatable {
        var label: String
        var act: IdeaAct
        var isMain = false
    }

    struct Question: Equatable {
        var id: String
        var text: String
        var choices: [String]
    }

    struct Answered: Equatable {
        var question: String
        var answer: String
    }

    var stage: Stage
    var look: Appearance
    var buttons: [Button]
    var answered: [Answered] = []
    /// The first question without an answer.
    var question: Question?
    /// Its buttons can put it by, or look into it again.
    var hasMore: Bool { [.new, .stopped, .asking, .reported].contains(stage) }

    /// `hasDraft` when an answer to the open question is chosen or written but not sent.
    init(_ idea: Idea, goal: GoalRow? = nil, hasDraft: Bool = false, now: Date = .now, calendar: Calendar = .current) {
        let row = idea.row, round = idea.report
        let all = (round?.report?.blocks ?? []).compactMap { block -> Question? in
            guard case let .question(id, text, choices) = block else { return nil }
            return Question(id: id, text: text, choices: choices)
        }
        let answers = round?.answers ?? [:]
        answered = all.compactMap { one in answers[one.id].map { Answered(question: one.text, answer: $0) } }

        if let ref = row.goal {
            let isReady = goal?.state == .ready
            stage = isReady ? .ready : .planned
            look = row.look(isPlanReady: isReady)
            buttons = [Button(label: "Open the plan", act: .openPlan(ref), isMain: isReady)]
        } else if row.planning {
            stage = .planning
            look = row.look()
            buttons = []
        } else if row.state == .digging {
            stage = .researching
            look = row.look()
            buttons = []
        } else if row.state == .shelved || row.state == .dropped || row.state == .planned {
            stage = row.state == .shelved ? .shelved : row.state == .dropped ? .dropped : .planned
            look = row.look()
            buttons = []
        } else if idea.error != nil {
            stage = .stopped
            look = Appearance(word: "Research stopped", icon: .stop, tone: .failed)
            buttons = [Button(label: "Plan it anyway", act: .plan), Button(label: "Research again", act: .research, isMain: true)]
        } else if row.state == .reported, row.questions > 0, let open = all.first(where: { answers[$0.id] == nil }) {
            stage = .asking
            question = open
            look = row.look()
            buttons = [
                Button(label: hasDraft ? "Send and plan" : answered.isEmpty ? "Plan it without answers" : "Plan it anyway", act: .plan),
                Button(label: "Send answer", act: .answer, isMain: true),
            ]
        } else if row.state == .reported {
            stage = .reported
            let when = round?.finishedAt.map { "Report from \(Lost.time($0, now: now, calendar: calendar))" }
            look = Appearance(word: when ?? "Report ready", icon: .ideas, tone: .plain)
            buttons = [Button(label: "Plan it", act: .plan, isMain: true)]
        } else {
            stage = .new
            look = Appearance(word: "Idea", icon: .ideas, tone: .plain)
            buttons = [Button(label: "Plan it", act: .plan), Button(label: "Research it", act: .research, isMain: true)]
        }
    }
}

extension IdeaRow {
    /// How it is in a list. `isPlanReady` when the goal it became hasn't been run.
    func look(isPlanReady: Bool = false, hasDraft: Bool = false) -> Appearance {
        if isPlanReady { return Appearance(word: "Plan ready", icon: .ideas, tone: .needs) }
        if planning { return Appearance(word: "Planning", icon: .ideas, tone: .working) }
        switch state {
        case .digging: return Appearance(word: "Researching", icon: .ideas, tone: .working)
        case .reported where questions > 0:
            let words = questions == 1 ? "1 question" : "\(questions) questions"
            return Appearance(word: (hasDraft ? "Draft · " : "") + words, icon: .ideas, tone: .needs)
        case .reported: return Appearance(word: "Report ready", icon: .ideas, tone: .done)
        case .planned: return Appearance(word: "Planned", icon: .ideas, tone: .idle)
        case .shelved: return Appearance(word: "Shelved", icon: .ideas, tone: .idle)
        case .dropped: return Appearance(word: "Dropped", icon: .ideas, tone: .idle)
        case .new, .unknown: return Appearance(word: nil, icon: .ideas, tone: .idle)
        }
    }
}
