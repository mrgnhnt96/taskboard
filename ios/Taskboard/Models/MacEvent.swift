import Foundation

/// What the event stream tells.
enum MacEvent: Equatable, Sendable {
    case hello(Mac)
    case mac(Mac)
    /// Events were missed: what's on the screen has to be read again.
    case reset
    /// This phone was removed on the Mac.
    case removed
    case needs(NeedsItem), needsGone(key: String, how: String?, at: Date?)
    /// The answers that wait for work hours changed.
    case held
    case goal(GoalRow), goalGone(String)
    case goalPlan(GoalPlan), goalPlanGone(Int)
    case task(TaskRow), taskGone(String)
    case idea(IdeaRow), ideaGone(String)
    case issue(IssueRow), issueGone(String)
    case releases(project: String), handled(project: String?)

    /// Nil for a kind this app doesn't know.
    init?(_ raw: RawEvent) throws {
        struct OneMac: Decodable { var mac: Mac }
        struct Item: Decodable { var item: NeedsItem }
        struct Key: Decodable { var key: String; var how: String?; var at: Date? }
        struct OneGoal: Decodable { var goal: GoalRow }
        struct Plan: Decodable { var plan: GoalPlan }
        struct Id: Decodable { var id: Int }
        struct OneTask: Decodable { var task: TaskRow }
        struct OneIdea: Decodable { var idea: IdeaRow }
        struct OneIssue: Decodable { var issue: IssueRow }
        struct Ref: Decodable { var ref: String }
        struct Where: Decodable { var project: String? }
        func read<T: Decodable>(_: T.Type) throws -> T { try JSONDecoder.phone.decode(T.self, from: Data(raw.data.utf8)) }

        switch raw.event {
        case "hello": self = .hello(try read(OneMac.self).mac)
        case "mac": self = .mac(try read(OneMac.self).mac)
        case "reset": self = .reset
        case "removed": self = .removed
        case "needs": self = .needs(try read(Item.self).item)
        case "needs_gone":
            let gone = try read(Key.self)
            self = .needsGone(key: gone.key, how: gone.how, at: gone.at)
        case "held": self = .held
        case "goal": self = .goal(try read(OneGoal.self).goal)
        case "goal_gone": self = .goalGone(try read(Ref.self).ref)
        case "goal_plan": self = .goalPlan(try read(Plan.self).plan)
        case "goal_plan_gone": self = .goalPlanGone(try read(Id.self).id)
        case "task": self = .task(try read(OneTask.self).task)
        case "task_gone": self = .taskGone(try read(Ref.self).ref)
        case "idea": self = .idea(try read(OneIdea.self).idea)
        case "idea_gone": self = .ideaGone(try read(Ref.self).ref)
        case "issue": self = .issue(try read(OneIssue.self).issue)
        case "issue_gone": self = .issueGone(try read(Ref.self).ref)
        case "releases": self = .releases(project: try read(Where.self).project ?? "")
        case "handled": self = .handled(project: try read(Where.self).project)
        default: return nil
        }
    }
}
