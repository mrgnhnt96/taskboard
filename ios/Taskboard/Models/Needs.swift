import Foundation

/// Something that waits on the owner.
struct NeedsItem: Row {
    enum Kind: String, OpenWord { case question, design, todo, stage, failed, lost, plan, alert, unknown }

    struct Ask: Codable, Equatable, Sendable {
        struct Option: Codable, Equatable, Sendable {
            var label: String
            var description: String?
        }

        struct Question: Codable, Equatable, Sendable {
            var question: String
            var header: String?
            var multi: Bool
            var options: [Option]
        }

        /// It's a picker in the terminal. An older Mac takes only its own options.
        var picker: Bool
        var questions: [Question]
    }

    struct Later: Codable, Equatable, Sendable {
        var until: String?
        var afterGoal: String?
        /// Until the owner is back.
        var back: Bool?
    }

    /// The owner's answer, while it waits for work hours to start.
    struct Held: Codable, Equatable, Sendable {
        var said: String
        /// A minute on the Mac's clock.
        var until: String
        /// What was picked for each question of a picker, and the words written beside it.
        var answers: [[Int]]?
        var other: [String?]?
    }

    /// Names this exact question. It changes when what's asked does.
    var key: String
    var kind: Kind
    var at: Date
    var urgent: Bool
    var project: String?
    var ref: String?
    var goal: GoalLink?
    var wave: Int?
    /// The goal plan it's about.
    var plan: Int?
    var title: String
    var text: String
    var background: String?
    /// How many tasks can't go on until it's settled. This and the next four are missing from an older Mac's.
    var holds: Int?
    /// What a design changes.
    var changes: String?
    /// A to-do's, when it's written as a list. `background` is what came before them.
    var steps: [String]?
    /// The tasks a review stop comes after, and those that start when it goes on.
    var finished: [String]?
    var next: [String]?
    var ask: Ask?
    var can: [Can]
    /// Those of `can` that ask for Face ID.
    var faceId: [Can]
    var putOffId: String?
    var later: Later?
    var held: Held?
    var cut: [String]
    var id: String { key }
}

/// A to-do the owner closed today without doing it.
struct ClosedTodo: Row {
    enum How: String, OpenWord { case notNeeded = "not_needed", cantDo = "cant_do", unknown }

    var ref: String
    var title: String
    var project: String
    var goal: GoalLink?
    var how: How
    var at: Date
    var id: String { ref }
}

/// Something the Mac settled on the owner's behalf.
struct Handled: Codable, Equatable, Sendable, Identifiable {
    var id: Int
    var at: Date
    var by: String
    var item: String?
    var verdict: String?
    var text: String
    var why: String?
    var ref: String?
    var title: String?
    var task: String?
    var project: String?
    var goal: String?
    var canPull: Bool
}
