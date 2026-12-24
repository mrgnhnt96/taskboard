import '../api/read.dart';
import '../models/json.dart';
import '../models/later.dart';
import '../models/mac.dart';
import '../models/mac_event.dart';
import '../models/needs.dart';
import '../models/releases.dart';
import '../models/work.dart';
import 'detail.dart';
import 'listing.dart';
import 'mac_store.dart';

/// What a screen can show of a Mac. Dispose of what these give when it leaves the screen.
extension Contents on MacStore {
  // Lists

  /// What a goal or a task waits for is looked up in it, so it's read to its end.
  Listing<NeedsItem> needs({bool later = false, String? project}) => Listing(
    this,
    ListRead.needs(later: later, project: project),
    isWhole: !later,
    change: (event) => switch (event) {
      NeedsChanged(:final item) => RowNow(
        item,
        belongs: (item.later != null) == later && _fits(item.project, project),
      ),
      NeedsGone(:final key) => RowGone(key),
      _ => null,
    },
  );

  /// What was answered for when work hours start, next to go first. Its Mac's `features` has `held`.
  Listing<NeedsItem> held() => Listing(
    this,
    ListRead.held,
    change: (event) => switch (event) {
      HeldChanged() => const Unclear(),
      NeedsChanged(:final item) => RowGone(item.key),
      _ => null,
    },
  );

  /// What was closed today. Its Mac's `features` has `closed`.
  Listing<ClosedTodo> closed() => Listing(
    this,
    ListRead.closed,
    change: (event) => switch (event) {
      NeedsChanged(item: NeedsItem(kind: NeedsKind.todo, :final ref?)) => RowGone(ref),
      NeedsGone() => const Unclear(),
      _ => null,
    },
  );

  Listing<GoalRow> goals(GoalState state, {String? project}) => Listing(
    this,
    ListRead.goals(state, project: project),
    comesFirst: (one, other) => one.updatedAt.isAfter(other.updatedAt),
    change: (event) => switch (event) {
      GoalChanged(:final goal) => RowNow(goal, belongs: goal.state == state && _fits(goal.project, project)),
      GoalGone(:final ref) => RowGone(ref),
      _ => null,
    },
  );

  Listing<GoalPlan> goalPlans() => Listing(
    this,
    ListRead.goalPlans,
    change: (event) => switch (event) {
      GoalPlanChanged(:final plan) => RowNow(plan, belongs: plan.ref == null || plan.row != null),
      GoalPlanGone(:final id) => RowGone(id),
      _ => null,
    },
  );

  /// `goal` is a goal's ref, or `none` for tasks outside goals. The last three only go with a goal, to a Mac whose
  /// `features` has `goal_filters`.
  Listing<TaskRow> tasks({
    String? goal,
    TaskState? state,
    String? project,
    Set<TaskGroup>? groups,
    String? words,
    int? wave,
  }) => Listing(
    this,
    ListRead.tasks(goal: goal, state: state, project: project, groups: groups, words: words, wave: wave),
    // A goal's tasks come in its own order.
    comesFirst: goal != null && goal != 'none' ? null : (one, other) => one.updatedAt.isAfter(other.updatedAt),
    change: (event) => switch (event) {
      // Only the Mac knows which tasks words find.
      TaskChanged(:final task) when words != null => goal == task.goal?.ref ? const Unclear() : null,
      TaskChanged(:final task) => RowNow(
        task,
        belongs:
            (goal == null || goal == (task.goal?.ref ?? 'none')) &&
            (state == null || state == task.listedAs) &&
            (groups == null || groups.contains(task.group)) &&
            (wave == null || wave == task.wave) &&
            _fits(task.project, project),
      ),
      TaskGone(:final ref) => RowGone(ref),
      _ => null,
    },
  );

  Listing<IdeaRow> ideas({String? project, IdeaState? state}) => Listing(
    this,
    ListRead.ideas(project: project, state: state),
    change: (event) => switch (event) {
      IdeaChanged(:final idea) => RowNow(
        idea,
        belongs:
            _fits(idea.project, project) &&
            (state == null
                ? idea.state != IdeaState.shelved && idea.state != IdeaState.dropped
                : idea.state == state),
      ),
      IdeaGone(:final ref) => RowGone(ref),
      _ => null,
    },
  );

  Listing<IssueRow> backlog({String? project, IssueKind? kind}) => Listing(
    this,
    ListRead.backlog(project: project, kind: kind),
    comesFirst: (one, other) => one.createdAt.isAfter(other.createdAt),
    change: (event) => switch (event) {
      IssueChanged(:final issue) => RowNow(
        issue,
        belongs: _fits(issue.project, project) && (kind == null || kind == issue.kind),
      ),
      IssueGone(:final ref) => RowGone(ref),
      _ => null,
    },
  );

  // Nothing tells of these but the thing they belong to.

  Listing<Project> projects() => Listing(this, ListRead.projects, change: (_) => null);

  Listing<HistoryEntry> history(String ref) =>
      Listing(this, ListRead.history(of: ref), change: (event) => _isAbout(event, ref) ? const Unclear() : null);

  Listing<Attachment> attachments(String ref) =>
      Listing(this, ListRead.attachments(of: ref), change: (event) => _isAbout(event, ref) ? const Unclear() : null);

  /// `ref` is a release's, or `unreleased`.
  Listing<ReleaseWork> work(String ref, {required String project}) => Listing(
    this,
    ListRead.work(of: ref, project: ref == 'unreleased' ? project : null),
    change: (event) => _isReleases(event, project) ? const Unclear() : null,
  );

  // One thing at a time

  Detail<Goal> goal(String ref) => Detail(this, Read.goal(ref), isNamed: (event) => _isAbout(event, ref));
  Detail<Task> task(String ref) => Detail(this, Read.task(ref), isNamed: (event) => _isAbout(event, ref));
  Detail<Idea> idea(String ref) => Detail(this, Read.idea(ref), isNamed: (event) => _isAbout(event, ref));
  Detail<Issue> issue(String ref) => Detail(this, Read.issue(ref), isNamed: (event) => _isAbout(event, ref));

  Detail<GoalPlan> goalPlan(int id) => Detail(
    this,
    Read.goalPlan(id),
    isNamed: (event) => switch (event) {
      GoalPlanChanged(:final plan) => plan.id == id,
      GoalPlanGone(id: final gone) => gone == id,
      _ => false,
    },
  );

  /// `ref` is a release's, or `unreleased`.
  Detail<Release> release(String ref, {required String project}) => Detail(
    this,
    Read.release(ref, project: ref == 'unreleased' ? project : null),
    isNamed: (event) => _isReleases(event, project),
  );

  Detail<Releases> releases(String project) =>
      Detail(this, Read.releases(project: project), isNamed: (event) => _isReleases(event, project));

  Detail<Paged<Handled>> handled({String? project}) => Detail(
    this,
    Read.handled(project: project),
    isNamed: (event) =>
        event is HandledChanged && (project == null || event.project == null || event.project == project),
  );

  /// Changes only by what this phone does, so it's read when shown and refreshed after.
  Detail<Me> me() => Detail(this, Read.me, isNamed: (_) => false);

  static bool _fits(String? project, String? filter) => filter == null || project == filter;

  static bool _isReleases(MacEvent event, String project) => event is ReleasesChanged && event.project == project;

  static bool _isAbout(MacEvent event, String ref) => switch (event) {
    GoalChanged(:final goal) => goal.ref == ref,
    TaskChanged(:final task) => task.ref == ref,
    IdeaChanged(:final idea) => idea.ref == ref,
    IssueChanged(:final issue) => issue.ref == ref,
    GoalPlanChanged(plan: GoalPlan(:final id)) || GoalPlanGone(:final id) => 'plan:$id' == ref,
    GoalGone(ref: final gone) || TaskGone(ref: final gone) || IdeaGone(ref: final gone) || IssueGone(ref: final gone) =>
      gone == ref,
    _ => false,
  };
}
