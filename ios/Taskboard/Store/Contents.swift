import Foundation

/// What a screen can show of a Mac. Hold on to what these give for as long as it's on the screen.
extension MacStore {
    // MARK: - Lists

    func needs(later: Bool = false, project: String? = nil) -> Listing<NeedsItem> {
        Listing(.needs(later: later, project: project), in: self) {
            switch $0 {
            case let .needs(item): .row(item, belongs: (item.later != nil) == later && Self.fits(item.project, project))
            case let .needsGone(key, _, _): .gone(key)
            default: nil
            }
        }
    }

    /// What was answered for when work hours start, next to go first. Its Mac's `features` has `held`.
    func held() -> Listing<NeedsItem> {
        Listing(.held, in: self) {
            switch $0 {
            case .held: .unclear
            case let .needs(item): .gone(item.key)
            default: nil
            }
        }
    }

    /// What was closed today. Its Mac's `features` has `closed`.
    func closed() -> Listing<ClosedTodo> {
        Listing(.closed, in: self) {
            switch $0 {
            case let .needs(item): item.kind == .todo ? item.ref.map { .gone($0) } : nil
            case .needsGone: .unclear
            default: nil
            }
        }
    }

    func goals(_ state: GoalRow.State, project: String? = nil) -> Listing<GoalRow> {
        Listing(.goals(state, project: project), in: self, comesFirst: { $0.updatedAt > $1.updatedAt }) {
            switch $0 {
            case let .goal(goal): .row(goal, belongs: goal.state == state && Self.fits(goal.project, project))
            case let .goalGone(ref): .gone(ref)
            default: nil
            }
        }
    }

    func goalPlans() -> Listing<GoalPlan> {
        Listing(.goalPlans, in: self) {
            switch $0 {
            case let .goalPlan(plan): .row(plan, belongs: plan.goal == nil)
            case let .goalPlanGone(id): .gone(id)
            default: nil
            }
        }
    }

    /// `goal` is a goal's ref, or `none` for tasks outside goals.
    func tasks(goal: String? = nil, state: TaskState? = nil, project: String? = nil) -> Listing<TaskRow> {
        // A goal's tasks come in its own order.
        let inGoal = goal != nil && goal != "none"
        return Listing(
            .tasks(goal: goal, state: state, project: project), in: self,
            comesFirst: inGoal ? nil : { $0.updatedAt > $1.updatedAt }
        ) {
            switch $0 {
            case let .task(task):
                .row(task, belongs: (goal == nil || goal == task.goal?.ref ?? "none") && (state == nil || state == task.listedAs)
                    && Self.fits(task.project, project))
            case let .taskGone(ref): .gone(ref)
            default: nil
            }
        }
    }

    func ideas(project: String? = nil, state: IdeaRow.State? = nil) -> Listing<IdeaRow> {
        Listing(.ideas(project: project, state: state?.rawValue), in: self) {
            switch $0 {
            case let .idea(idea):
                .row(idea, belongs: Self.fits(idea.project, project)
                    && (state.map { $0 == idea.state } ?? ![.shelved, .dropped].contains(idea.state)))
            case let .ideaGone(ref): .gone(ref)
            default: nil
            }
        }
    }

    func backlog(project: String? = nil, kind: IssueRow.Kind? = nil) -> Listing<IssueRow> {
        Listing(.backlog(project: project, kind: kind), in: self, comesFirst: { $0.createdAt > $1.createdAt }) {
            switch $0 {
            case let .issue(issue): .row(issue, belongs: Self.fits(issue.project, project) && (kind == nil || kind == issue.kind))
            case let .issueGone(ref): .gone(ref)
            default: nil
            }
        }
    }

    // Nothing tells of these but the thing they belong to.

    func projects() -> Listing<Project> { Listing(.projects, in: self) { _ in nil } }

    func history(of ref: String) -> Listing<HistoryEntry> {
        Listing(.history(of: ref), in: self) { Self.isAbout($0, ref) ? .unclear : nil }
    }

    func attachments(of ref: String) -> Listing<Attachment> {
        Listing(.attachments(of: ref), in: self) { Self.isAbout($0, ref) ? .unclear : nil }
    }

    func work(in release: String, project: String) -> Listing<ReleaseWork> {
        Listing(.work(in: release, project: release == "unreleased" ? project : nil), in: self) {
            $0 == .releases(project: project) ? .unclear : nil
        }
    }

    // MARK: - Pages

    func goal(_ ref: String) -> Page<Goal> { Page(.goal(ref), in: self) { Self.isAbout($0, ref) } }
    func task(_ ref: String) -> Page<BoardTask> { Page(.task(ref), in: self) { Self.isAbout($0, ref) } }
    func idea(_ ref: String) -> Page<Idea> { Page(.idea(ref), in: self) { Self.isAbout($0, ref) } }
    func issue(_ ref: String) -> Page<Issue> { Page(.issue(ref), in: self) { Self.isAbout($0, ref) } }

    func goalPlan(_ id: Int) -> Page<GoalPlan> {
        Page(.goalPlan(id), in: self) {
            switch $0 {
            case let .goalPlan(plan): plan.id == id
            case let .goalPlanGone(gone): gone == id
            default: false
            }
        }
    }

    /// `ref` is a release's, or `unreleased`.
    func release(_ ref: String, project: String) -> Page<Release> {
        Page(.release(ref, project: ref == "unreleased" ? project : nil), in: self) { $0 == .releases(project: project) }
    }

    func releases(project: String) -> Page<Releases> {
        Page(.releases(project: project), in: self) { $0 == .releases(project: project) }
    }

    func handled(project: String? = nil) -> Page<Paged<Handled>> {
        Page(.handled(project: project), in: self) {
            if case let .handled(changed) = $0 { project == nil || changed == nil || changed == project } else { false }
        }
    }

    /// Changes only by what this phone does, so it's read when shown and refreshed after.
    func me() -> Page<Me> { Page(.me, in: self) { _ in false } }

    // MARK: -

    private static func fits(_ project: String?, _ filter: String?) -> Bool { filter == nil || project == filter }

    private static func isAbout(_ event: MacEvent, _ ref: String) -> Bool {
        switch event {
        case let .goal(goal): goal.ref == ref
        case let .task(task): task.ref == ref
        case let .idea(idea): idea.ref == ref
        case let .issue(issue): issue.ref == ref
        case let .goalGone(gone), let .taskGone(gone), let .ideaGone(gone), let .issueGone(gone): gone == ref
        default: false
        }
    }
}

extension TaskRow {
    /// The state it's listed under.
    var listedAs: TaskState? {
        switch status {
        case .working: .running
        case .queued: starting ? .running : .queued
        case .needs: .needs
        case .planned: .planned
        case .done: .done
        case .unknown: nil
        }
    }
}
