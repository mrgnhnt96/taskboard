import Foundation

/// One thing the owner asked for, made when they tapped. Its `request_id` and body never change, so sending the same
/// action again after a lost connection can't do it twice. Nothing keeps an action to send it later.
struct Action<Value: Decodable & Sendable>: Sendable, Identifiable {
    let id: UUID
    let call: Call

    init(_ target: String, _ body: [String: JSON] = [:], face: Bool = false, timeout: TimeInterval = 30, id: UUID = UUID()) {
        self.id = id
        let body = body.merging(["request_id": .text(id.uuidString.lowercased())]) { _, new in new }
        call = Call(
            method: "POST", target: target, body: try? JSONEncoder.phone.encode(JSON.object(body)), face: face,
            headers: ["Content-Type": "application/json"], timeout: timeout
        )
    }

    func value(_ body: Data) throws(MacError) -> Value {
        do { return try JSONDecoder.phone.decode(Value.self, from: body) } catch { throw .unreadable }
    }
}

/// What a request's body is made of. A nil field is left out.
enum JSON: Encodable, Equatable, Sendable {
    case text(String), number(Int), flag(Bool), list([JSON]), object([String: JSON]), null

    func encode(to encoder: any Encoder) throws {
        var box = encoder.singleValueContainer()
        switch self {
        case let .text(value): try box.encode(value)
        case let .number(value): try box.encode(value)
        case let .flag(value): try box.encode(value)
        case let .list(value): try box.encode(value)
        case let .object(value): try box.encode(value)
        case .null: try box.encodeNil()
        }
    }
}

private func fields(_ all: [(String, JSON?)]) -> [String: JSON] {
    all.reduce(into: [:]) { body, field in body[field.0] = field.1 }
}

private func text(_ value: String?) -> JSON? { value.map(JSON.text) }
private func number(_ value: Int?) -> JSON? { value.map(JSON.number) }
private func flag(_ value: Bool?) -> JSON? { value.map(JSON.flag) }

// MARK: - What the Mac answers

/// It's done, and there's nothing more to say.
struct Done: Decodable, Equatable, Sendable {}
struct Held: Decodable, Equatable, Sendable {
    /// When the answer goes out, on the Mac's clock. Nil: it went.
    var heldUntil: String?
}
struct Said: Decodable, Equatable, Sendable { var said: String? }
struct Started: Decodable, Equatable, Sendable {
    /// When the usage limit makes it wait, in words.
    var limitHint: String?
}
struct Restarted: Decodable, Equatable, Sendable { var restartedNow: Int? }
struct Stopped: Decodable, Equatable, Sendable {
    var tasks: [String]
    var paused: [String]
}
struct Made: Decodable, Equatable, Sendable {
    var ref: String
    var status: String?
}
/// What a goal that was dropped was planned from.
struct DroppedGoal: Decodable, Equatable, Sendable {
    var words: String
    var project: String
}
struct Planned: Decodable, Equatable, Sendable { var plan: GoalPlan }
struct HoursSet: Decodable, Equatable, Sendable { var hours: Mac.Hours }
struct PushSet: Decodable, Equatable, Sendable { var push: Push }
struct AlertsSet: Decodable, Equatable, Sendable { var alerts: Alerts }

// MARK: - What waits on the owner. `for` is the key of the item they saw.

enum AnswerWhen: String, Sendable { case now, morning }

extension Action where Value == Held {
    static func answer(_ task: String, for key: String, _ words: String, when: AnswerWhen = .now) -> Self {
        .init(Target.path("tasks", Target.number(task), "answer"), ["for": .text(key), "text": .text(words), "when": .text(when.rawValue)])
    }

    /// The numbers of the options picked for each question, and the owner's own words beside them. `other` and `morning` are
    /// for a Mac that takes them. It answers once the terminal took them.
    static func pick(_ task: String, for key: String, _ picks: [[Int]], other: [String?]? = nil, when: AnswerWhen = .now) -> Self {
        .init(
            Target.path("tasks", Target.number(task), "pick"),
            fields([
                ("for", .text(key)), ("answers", .list(picks.map { .list($0.map(JSON.number)) })),
                ("other", other.map { .list($0.map { $0.map(JSON.text) ?? .null }) }), ("when", when == .now ? nil : .text(when.rawValue)),
            ]),
            timeout: 75
        )
    }
}

extension Action where Value == Done {
    /// Drops the answer that waits for work hours, and the question waits on the owner again.
    static func takeBack(_ task: String, for key: String) -> Self {
        .init(Target.path("tasks", Target.number(task), "take-back"), ["for": .text(key)])
    }

    static func approveDesign(_ task: String, for key: String) -> Self {
        .init(Target.path("tasks", Target.number(task), "design", "approve"), ["for": .text(key)])
    }

    static func changeDesign(_ task: String, for key: String, note: String) -> Self {
        .init(Target.path("tasks", Target.number(task), "design", "changes"), ["for": .text(key), "note": .text(note)])
    }

    static func did(_ task: String, for key: String, note: String? = nil) -> Self {
        .init(Target.path("tasks", Target.number(task), "did"), fields([("for", .text(key)), ("note", text(note))]))
    }

    static func notNeeded(_ task: String, for key: String, note: String? = nil) -> Self {
        ownerAnswer(task, key, "not_needed", note: note, until: nil)
    }

    /// The Mac has an agent look for another way.
    static func cantDo(_ task: String, for key: String, note: String? = nil) -> Self {
        ownerAnswer(task, key, "cant_do", note: note, until: nil)
    }

    /// Undoes either of them, or Done: it waits on the owner again under a new key.
    static func reopen(_ task: String) -> Self { .init(Target.path("tasks", Target.number(task), "owner-reopen")) }

    /// `until` is a day, `YYYY-MM-DD`.
    static func stillWaiting(_ task: String, for key: String, note: String? = nil, until: String? = nil) -> Self {
        ownerAnswer(task, key, "waiting", note: note, until: until)
    }

    private static func ownerAnswer(_ task: String, _ key: String, _ answer: String, note: String?, until: String?) -> Self {
        .init(
            Target.path("tasks", Target.number(task), "owner-answer"),
            fields([("for", .text(key)), ("answer", .text(answer)), ("note", text(note)), ("until", text(until))])
        )
    }

    /// `face` is whether the item's `face_id` lists `continue`.
    static func continueWave(_ goal: String, _ wave: Int, for key: String, face: Bool) -> Self {
        .init(Target.path("goals", Target.number(goal), "waves", "\(wave)", "continue"), ["for": .text(key)], face: face)
    }
}

enum PutOff: Equatable, Sendable {
    case minutes(Int), tomorrow, back, after(goal: String)
}

extension Action where Value == Done {
    /// `id` is the item's `put_off_id`.
    static func putOff(_ id: String, _ until: PutOff) -> Self {
        let body: [String: JSON] = switch until {
        case let .minutes(count): ["mins": .number(count)]
        case .tomorrow: ["until": .text("tomorrow")]
        case .back: ["until": .text("back")]
        case let .after(goal): ["after_goal": .text(goal)]
        }
        return .init(Target.path("alerts", id, "snooze"), body)
    }

    static func bringBack(_ id: String) -> Self { .init(Target.path("alerts", id, "restore")) }
}

extension Action where Value == Said {
    static func pullBack(_ handled: Int) -> Self { .init(Target.path("handled", "\(handled)", "pull-back")) }
}

// MARK: - Running work

/// When to start: as the board sees fit, or at a minute on the Mac's clock (`YYYY-MM-DDTHH:MM`).
enum StartAt: Sendable, Equatable {
    case soon, at(String)
}

extension Action where Value == Started {
    static func run(_ goal: String, now: Bool? = nil, at: StartAt = .soon, pastLimit: Bool? = nil) -> Self {
        .init(
            Target.path("goals", Target.number(goal), "run"),
            fields([("now", flag(now)), ("at", at.json), ("past_limit", flag(pastLimit))]), face: true
        )
    }

    static func unscheduleGoal(_ goal: String) -> Self { .init(Target.path("goals", Target.number(goal), "run"), ["at": .text("off")]) }

    static func start(_ task: String, at: StartAt = .soon, pastLimit: Bool? = nil) -> Self {
        .init(
            Target.path("tasks", Target.number(task), "start"),
            fields([("mode", .text("new")), ("at", at.json), ("past_limit", flag(pastLimit))]), face: true
        )
    }

    static func unscheduleTask(_ task: String) -> Self {
        .init(Target.path("tasks", Target.number(task), "start"), ["mode": .text("new"), "at": .text("off")])
    }
}

private extension StartAt {
    var json: JSON? {
        switch self {
        case .soon: nil
        case let .at(minute): .text(minute)
        }
    }
}

enum Resume: String, Sendable { case fresh, reopen }

extension Action where Value == Done {
    static func pause(_ goal: String) -> Self { .init(Target.path("goals", Target.number(goal)), ["paused": .flag(true)]) }

    static func unpause(_ goal: String) -> Self {
        .init(Target.path("goals", Target.number(goal)), ["paused": .flag(false)], face: true)
    }

    static func resume(_ task: String, _ how: Resume) -> Self {
        .init(Target.path("tasks", Target.number(task), "resume"), ["mode": .text(how.rawValue)], face: true)
    }

    static func tryAgain(_ task: String) -> Self { .init(Target.path("tasks", Target.number(task), "requeue"), face: true) }
}

extension Action where Value == Restarted {
    static func restart(_ goal: String) -> Self { .init(Target.path("goals", Target.number(goal), "restart"), face: true) }
}

extension Action where Value == Stopped {
    /// Tasks and goals, by ref.
    static func stop(_ refs: [String]) -> Self { .init(Target.path("tasks", "stop"), ["refs": .list(refs.map(JSON.text))]) }
}

// MARK: - Making things

extension Action where Value == Made {
    /// `start` runs it, which asks for Face ID. `notBacklog` says it's new although the backlog has something like it.
    static func newTask(
        _ title: String, detail: String? = nil, project: String, goal: String? = nil, start: Bool, notBacklog: Bool? = nil
    ) -> Self {
        .init(
            Target.path("tasks"),
            fields([
                ("title", .text(title)), ("detail", text(detail)), ("project", .text(project)),
                ("goal_id", number(goal.flatMap { Int(Target.number($0)) })), ("status", start ? nil : .text("planned")),
                ("pickup", start ? .object(["mode": .text("new")]) : nil), ("not_backlog", flag(notBacklog)),
            ]), face: start
        )
    }

    static func newIdea(_ title: String, detail: String? = nil, project: String) -> Self {
        .init(Target.path("ideas"), fields([("title", .text(title)), ("detail", text(detail)), ("project", .text(project))]))
    }

    static func newIssue(_ title: String, kind: IssueRow.Kind, project: String, detail: String? = nil) -> Self {
        .init(
            Target.path("backlog"),
            fields([("title", .text(title)), ("kind", .text(kind.rawValue)), ("project", .text(project)), ("detail", text(detail))])
        )
    }

    /// Makes a backlog item a task, which may start at once.
    static func promote(_ issue: String) -> Self {
        .init(Target.path("backlog", Target.number(issue), "promote"), ["where": .text("board")], face: true)
    }
}

extension Action where Value == Planned {
    static func planGoal(_ words: String, project: String, run: Bool) -> Self {
        .init(Target.path("phone", "goal-plans"), ["words": .text(words), "project": .text(project), "run": .flag(run)], face: run)
    }

    static func retryPlan(_ id: Int, words: String? = nil, run: Bool) -> Self {
        .init(Target.path("phone", "goal-plans", "\(id)", "retry"), fields([("words", text(words)), ("run", .flag(run))]), face: run)
    }
}

extension Action where Value == DroppedGoal {
    static func dropGoal(_ goal: String) -> Self { .init(Target.path("phone", "goals", Target.number(goal), "drop")) }
}

extension Action where Value == Done {
    static func restoreGoal(_ goal: String) -> Self { .init(Target.path("phone", "goals", Target.number(goal), "restore")) }

    static func dropPlan(_ id: Int) -> Self { .init(Target.path("phone", "goal-plans", "\(id)", "drop")) }

    static func answerIdea(_ idea: String, round: Int, question: String, _ answer: String) -> Self {
        .init(Target.path("ideas", idea, "answer"), ["round": .number(round), "question": .text(question), "answer": .text(answer)])
    }

    static func digIdea(_ idea: String, focus: String? = nil, web: Bool? = nil) -> Self {
        .init(Target.path("ideas", idea, "dig"), fields([("focus", text(focus)), ("web", flag(web))]))
    }

    static func planIdea(_ idea: String) -> Self { .init(Target.path("ideas", idea, "plan")) }
    static func shelveIdea(_ idea: String) -> Self { .init(Target.path("ideas", idea, "shelve")) }
    static func dropIdea(_ idea: String) -> Self { .init(Target.path("ideas", idea, "drop")) }

    static func reopenIssue(_ issue: String) -> Self { .init(Target.path("backlog", Target.number(issue), "reopen")) }

    static func dropIssue(_ issue: String, reason: String? = nil) -> Self {
        .init(Target.path("backlog", Target.number(issue), "drop"), fields([("reason", text(reason))]))
    }
}

// MARK: - Releases

enum CutWhen: Sendable, Equatable {
    case now
    /// Once these tasks and goals are done.
    case after([String])
}

extension Action where Value == Done {
    static func cutRelease(_ name: String, project: String, notes: String? = nil, _ when: CutWhen) -> Self {
        let when: (String, JSON) = switch when {
        case .now: ("now", .flag(true))
        case let .after(refs): ("after", .list(refs.map(JSON.text)))
        }
        return .init(
            Target.path("releases"), fields([("name", .text(name)), ("project", .text(project)), ("notes", text(notes)), when]), face: true
        )
    }

    static func cancelRelease(project: String) -> Self {
        .init(Target.path("releases", "pending", "cancel"), ["project": .text(project)])
    }
}

// MARK: - The Mac and this phone

enum AlertKind: String, Codable, Sendable, CaseIterable { case question, approve, broken, idle, finished }
/// Which of Apple's push services a token is for. It goes with `aps-environment` in project.yml.
enum PushEnvironment: String, Sendable {
    case sandbox, production

    #if DEBUG
    static let current = sandbox
    #else
    static let current = production
    #endif
}

extension Action where Value == HoursSet {
    /// `until` is `HH:MM` on the Mac's clock. Nil goes back to its usual hours.
    static func workToday(until: String?) -> Self { .init(Target.path("hours"), ["today_until": .text(until ?? "off")]) }
}

extension Action where Value == PushSet {
    static func push(token: String, _ environment: PushEnvironment) -> Self {
        .init(Target.path("phone", "push"), ["token": .text(token), "environment": .text(environment.rawValue)])
    }
}

extension Action where Value == AlertsSet {
    static func alerts(_ changes: [AlertKind: Bool]) -> Self {
        .init(Target.path("phone", "alerts"), changes.reduce(into: [:]) { $0[$1.key.rawValue] = .flag($1.value) })
    }
}

extension Action where Value == Done {
    /// Unpairs this phone.
    static var leave: Self { .init(Target.path("phone", "leave")) }
}
