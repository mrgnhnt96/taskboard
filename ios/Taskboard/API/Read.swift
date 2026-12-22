import Foundation

/// Something to read from a Mac.
struct Read<Value: Decodable & Sendable>: Sendable {
    let target: String

    init(_ path: String, _ query: [(String, String?)] = []) { target = Target.query(path, query) }

    func value(_ body: Data) throws(MacError) -> Value {
        do { return try JSONDecoder.phone.decode(Value.self, from: body) } catch { throw .unreadable }
    }
}

/// A list read a page at a time.
struct ListRead<Item: Codable & Sendable>: Sendable {
    let path: String
    let query: [(String, String?)]

    init(_ path: String, _ query: [(String, String?)] = []) {
        self.path = path
        self.query = query
    }

    func page(_ cursor: String? = nil, limit: Int? = nil) -> Read<Paged<Item>> {
        Read(path, query + [("limit", limit.map(String.init)), ("cursor", cursor)])
    }
}

extension Read where Value == Mac { static var mac: Self { .init(Target.path("phone", "mac")) } }
extension Read where Value == Me { static var me: Self { .init(Target.path("phone", "me")) } }
extension Read where Value == Goal { static func goal(_ ref: String) -> Self { .init(Target.path("phone", "goals", Target.number(ref))) } }
extension Read where Value == GoalPlan { static func goalPlan(_ id: Int) -> Self { .init(Target.path("phone", "goal-plans", "\(id)")) } }
extension Read where Value == BoardTask { static func task(_ ref: String) -> Self { .init(Target.path("phone", "tasks", Target.number(ref))) } }
extension Read where Value == Idea { static func idea(_ ref: String) -> Self { .init(Target.path("phone", "ideas", ref)) } }
extension Read where Value == Issue { static func issue(_ ref: String) -> Self { .init(Target.path("phone", "backlog", Target.number(ref))) } }

extension Read where Value == Release {
    /// `ref` is a release's, or `unreleased` with its project.
    static func release(_ ref: String, project: String? = nil) -> Self {
        .init(Target.path("phone", "releases", ref), [("project", project)])
    }
}

extension Read where Value == MoreText {
    /// The rest of a text named in an answer's `cut`. `of` is a ref, a needs item's key or `plan:7`.
    static func text(of: String, field: String, from: Int) -> Self {
        .init(Target.path("phone", "text"), [("of", of), ("field", field), ("from", "\(from)")])
    }
}

extension Read where Value == Releases {
    static func releases(project: String, limit: Int = 30, before: Int? = nil) -> Self {
        .init(Target.path("releases"), [("project", project), ("limit", "\(limit)"), ("before", before.map(String.init))])
    }
}

extension Read where Value == Paged<Handled> {
    static func handled(project: String? = nil, limit: Int = 30, before: String? = nil) -> Self {
        .init(Target.path("handled"), [("project", project), ("limit", "\(limit)"), ("before", before)])
    }
}

extension Read where Value == Hits {
    static func search(_ words: String, kind: String? = nil, project: String? = nil, limit: Int = 30) -> Self {
        .init(Target.path("search"), [("q", words), ("kind", kind), ("project", project), ("limit", "\(limit)")])
    }
}

extension ListRead where Item == Project { static var projects: Self { .init(Target.path("phone", "projects")) } }

extension ListRead where Item == NeedsItem {
    static func needs(later: Bool = false, project: String? = nil) -> Self {
        .init(Target.path("phone", "needs"), [("later", later ? "1" : nil), ("project", project)])
    }
}

extension ListRead where Item == NeedsItem {
    /// Those the owner answered for when work hours start.
    static var held: Self { .init(Target.path("phone", "needs", "held")) }
}

extension ListRead where Item == ClosedTodo { static var closed: Self { .init(Target.path("phone", "needs", "closed")) } }

extension ListRead where Item == GoalRow {
    static func goals(_ state: GoalRow.State, project: String? = nil) -> Self {
        .init(Target.path("phone", "goals"), [("state", state.rawValue), ("project", project)])
    }
}

extension ListRead where Item == GoalPlan { static var goalPlans: Self { .init(Target.path("phone", "goal-plans")) } }

/// The states tasks are listed by. A queued task that's starting counts as running.
enum TaskState: String, Sendable { case running, needs, queued, planned, done }

extension ListRead where Item == TaskRow {
    /// `goal` is a goal's ref, or `none` for tasks outside goals.
    static func tasks(goal: String? = nil, state: TaskState? = nil, project: String? = nil) -> Self {
        .init(Target.path("phone", "tasks"), [("goal", goal), ("state", state?.rawValue), ("project", project)])
    }
}

extension ListRead where Item == HistoryEntry {
    static func history(of ref: String) -> Self { .init(Target.path("phone", "history"), [("of", ref)]) }
}

extension ListRead where Item == Attachment {
    static func attachments(of ref: String) -> Self { .init(Target.path("phone", "attachments"), [("of", ref)]) }
}

extension ListRead where Item == IdeaRow {
    static func ideas(project: String? = nil, state: String? = nil) -> Self {
        .init(Target.path("phone", "ideas"), [("project", project), ("state", state)])
    }
}

extension ListRead where Item == IssueRow {
    static func backlog(project: String? = nil, kind: IssueRow.Kind? = nil) -> Self {
        .init(Target.path("phone", "backlog"), [("project", project), ("kind", kind?.rawValue)])
    }
}

extension ListRead where Item == ReleaseWork {
    static func work(in ref: String, project: String? = nil) -> Self {
        .init(Target.path("phone", "releases", ref, "work"), [("project", project)])
    }
}
