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

        /// It's a picker in the terminal, answered by choice alone.
        var picker: Bool
        var questions: [Question]
    }

    struct Later: Codable, Equatable, Sendable {
        var until: String?
        var afterGoal: String?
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
    var title: String
    var text: String
    var background: String?
    var ask: Ask?
    var can: [Can]
    /// Those of `can` that ask for Face ID.
    var faceId: [Can]
    var putOffId: String?
    var later: Later?
    var cut: [String]
    var id: String { key }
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
