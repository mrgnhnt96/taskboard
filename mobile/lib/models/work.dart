import 'json.dart';
import 'later.dart';
import 'shared.dart';

enum GoalState { ready, running, finished, unknown }

class GoalRow extends Row {
  GoalRow(super.json)
    : ref = json['ref']! as String,
      name = json['name']! as String,
      project = json['project']! as String,
      tldr = json['tldr'] as String?,
      state = wordOf(GoalState.values, json['state']! as String, GoalState.unknown),
      paused = json['paused']! as bool,
      startAt = json['start_at'] as String?,
      total = json['total']! as int,
      done = json['done']! as int,
      active = json['active']! as int,
      queued = json['queued']! as int,
      needs = json['needs']! as int,
      failed = json['failed']! as int,
      counts = maybe(json['counts'], GroupCounts.new),
      now = listOf(json['now'], NowTask.new),
      stuck = json['stuck'] as String?,
      stop = maybe(json['stop'], Unstopped.new),
      finishedAt = maybeDate(json['finished_at']),
      updatedAt = dateOf(json['updated_at']);

  final String ref;
  final String name;
  final String project;
  final String? tldr;
  final GoalState state;
  final bool paused;

  /// `YYYY-MM-DDTHH:MM` on the Mac's clock.
  final String? startAt;
  final int total;
  final int done;
  final int active;
  final int queued;
  final int needs;
  final int failed;

  /// Its tasks by group. Null on a Mac from before goals could be filtered.
  final GroupCounts? counts;
  final List<NowTask> now;
  final String? stuck;

  /// A stop that hasn't happened, of any of its tasks.
  final Unstopped? stop;
  final DateTime? finishedAt;
  final DateTime updatedAt;

  @override
  String get id => ref;
}

/// A stop that hasn't happened: the agent still works. A Mac from before it could tell says nothing.
class Unstopped extends Model {
  Unstopped(super.json) : asking = json['asking']! as bool, words = json['words']! as String;

  /// Midna is asking about it on the Mac. Otherwise it's over, and the words say why.
  final bool asking;
  final String words;
}

/// A task a goal is on now.
class NowTask extends Model {
  NowTask(super.json)
    : ref = json['ref']! as String,
      title = json['title']! as String,
      status = wordOf(TaskStatus.values, json['status']! as String, TaskStatus.unknown);

  final String ref;
  final String title;
  final TaskStatus status;
}

/// A goal's own page: its row and the rest.
class Goal extends GoalRow {
  Goal(super.json)
    : outcome = json['outcome'] as String?,
      result = json['result'] as String?,
      waves = listOf(json['waves'], Wave.new),
      planCheck = maybe(json['plan_check'], PlanCheck.new),
      plan = maybe(json['plan'], MadeFrom.new),
      attachments = json['attachments']! as int,
      needsKey = json['needs_key'] as String?,
      can = Can.all(json['can']),
      faceId = Can.all(json['face_id']),
      cut = textsOf(json['cut']);

  final String? outcome;
  final String? result;
  final List<Wave> waves;
  final PlanCheck? planCheck;
  final MadeFrom? plan;
  final int attachments;
  final String? needsKey;
  final List<Can> can;
  final List<Can> faceId;
  final List<String> cut;
}

class Wave extends Model {
  Wave(super.json)
    : wave = json['wave']! as int,
      name = json['name'] as String?,
      state = json['state']! as String,
      total = json['total']! as int,
      done = json['done']! as int,
      failed = json['failed']! as int,
      stopAfter = json['stop_after']! as bool,
      counts = maybe(json['counts'], GroupCounts.new);

  final int wave;
  final String? name;
  final String state;
  final int total;
  final int done;
  final int failed;
  final bool stopAfter;
  final GroupCounts? counts;
}

/// What a task means to the owner, most pressing first.
enum TaskGroup { needs, stuck, working, waiting, done }

/// How many tasks each group has.
class GroupCounts extends Model {
  GroupCounts(super.json) : _counts = {for (final group in TaskGroup.values) group: json[group.name]! as int};

  final Map<TaskGroup, int> _counts;

  int operator [](TaskGroup group) => _counts[group]!;
}

class PlanCheck extends Model {
  PlanCheck(super.json) : state = json['state']! as String, problems = textsOf(json['problems']);

  final String state;
  final List<String> problems;
}

enum GoalPlanState { planning, failed, planned, unknown }

/// A goal Claude is planning from the owner's words.
class GoalPlan extends Row {
  GoalPlan(super.json)
    : id = json['id']! as int,
      words = json['words']! as String,
      project = json['project']! as String,
      createdAt = dateOf(json['created_at']),
      state = wordOf(GoalPlanState.values, json['state']! as String, GoalPlanState.unknown),
      step = json['step'] as String?,
      error = json['error'] as String?,
      kind = wordOf(PlanKind.values, json['as'] as String? ?? 'goal', PlanKind.unknown),
      goal = json['goal'] as String?,
      task = json['task'] as String?,
      row = maybe(json['row'], TaskRow.new),
      attachments = json['attachments'] as int? ?? 0,
      other = maybe(json['other'], OtherPlan.new),
      run = json['run']! as bool,
      runDropped = json['run_dropped'] as String?,
      cut = textsOf(json['cut']);

  @override
  final int id;
  final String words;
  final String project;
  final DateTime createdAt;
  final GoalPlanState state;
  final String? step;
  final String? error;

  /// What was asked for.
  final PlanKind kind;
  final String? goal;
  final String? task;

  /// The task it made, until that's done or in a goal.
  final TaskRow? row;
  final int attachments;

  /// The same words planned as the other kind.
  final OtherPlan? other;
  final bool run;
  final String? runDropped;
  final List<String> cut;

  /// What it made.
  String? get ref => task ?? goal;
}

/// What a prompt is planned into.
enum PlanKind {
  /// Claude picks.
  auto,
  task,
  goal,
  unknown;

  PlanKind get other => this == task ? goal : task;

  static PlanKind of(String ref) => ref.startsWith('T') ? task : goal;
}

class OtherPlan {
  OtherPlan(Json json)
    : id = json['id']! as int,
      kind = wordOf(PlanKind.values, json['as']! as String, PlanKind.unknown),
      state = wordOf(GoalPlanState.values, json['state']! as String, GoalPlanState.unknown),
      ref = json['ref'] as String?;

  final int id;
  final PlanKind kind;
  final GoalPlanState state;
  final String? ref;
}

/// The plan a goal or a task was made from.
class MadeFrom {
  MadeFrom(Json json)
    : id = json['id']! as int,
      words = json['words']! as String,
      other = maybe(json['other'], OtherPlan.new),
      cut = textsOf(json['cut']);

  final int id;
  final String words;
  final OtherPlan? other;
  final List<String> cut;
}

enum TaskKind { agent, design, research, brainstorm, human, unknown }

enum TaskStatus { planned, queued, working, needs, done, unknown }

/// The states tasks are listed by. A queued task that's starting counts as running.
enum TaskState { running, needs, queued, planned, done }

class TaskRow extends Row {
  TaskRow(super.json)
    : ref = json['ref']! as String,
      title = json['title']! as String,
      project = json['project']! as String,
      goal = maybe(json['goal'], GoalLink.new),
      wave = json['wave'] as int?,
      kind = wordOf(TaskKind.values, json['kind']! as String, TaskKind.unknown),
      status = wordOf(TaskStatus.values, json['status']! as String, TaskStatus.unknown),
      failed = json['failed']! as bool,
      lost = json['lost']! as bool,
      starting = json['starting']! as bool,
      stopped = json['stopped'] as bool?,
      stop = maybe(json['stop'], Unstopped.new),
      latest = json['latest'] as String?,
      waiting = json['waiting'] as String?,
      startAt = json['start_at'] as String?,
      group = switch (json['group']) {
        final String word => TaskGroup.values.where((group) => group.name == word).firstOrNull,
        _ => null,
      },
      pr = maybe(json['pr'], PullRequest.new),
      updatedAt = dateOf(json['updated_at']);

  final String ref;
  final String title;
  final String project;
  final GoalLink? goal;
  final int? wave;
  final TaskKind kind;
  final TaskStatus status;
  final bool failed;
  final bool lost;
  final bool starting;

  /// The owner closed its terminal. A Mac from before phones could tell says nothing.
  final bool? stopped;

  /// A stop that hasn't happened.
  final Unstopped? stop;
  final String? latest;
  final String? waiting;
  final String? startAt;

  /// Null on a Mac from before goals could be filtered.
  final TaskGroup? group;
  final PullRequest? pr;
  final DateTime updatedAt;

  @override
  String get id => ref;

  /// The state it's listed under.
  TaskState? get listedAs => switch (status) {
    TaskStatus.working => TaskState.running,
    TaskStatus.queued => starting ? TaskState.running : TaskState.queued,
    TaskStatus.needs => TaskState.needs,
    TaskStatus.planned => TaskState.planned,
    TaskStatus.done => TaskState.done,
    TaskStatus.unknown => null,
  };
}

/// A task's pull request. Only the task's own page has what comes after `review`.
class PullRequest extends Model {
  PullRequest(super.json)
    : num = json['num']! as int,
      checks = json['checks'] as String?,
      review = json['review'] as String?,
      url = json['url'] as String?,
      title = json['title'] as String?,
      label = json['label'] as String?,
      failing = maybeTexts(json['failing']) ?? const [];

  final int num;
  final String? checks;
  final String? review;
  final String? url;
  final String? title;
  final String? label;
  final List<String> failing;
}

/// A task's own page: its row and the rest.
class Task extends TaskRow {
  Task(super.json)
    : detail = json['detail'] as String?,
      doneWhen = json['done_when'] as String?,
      estMin = json['est_min'] as int?,
      plan = maybe(json['plan'], MadeFrom.new),
      result = json['result'] as String?,
      startedAt = maybeDate(json['started_at']),
      finishedAt = maybeDate(json['finished_at']),
      attachments = json['attachments']! as int,
      needsKey = json['needs_key'] as String?,
      can = Can.all(json['can']),
      faceId = Can.all(json['face_id']),
      cut = textsOf(json['cut']);

  final String? detail;
  final String? doneWhen;
  final int? estMin;
  final MadeFrom? plan;
  final String? result;
  final DateTime? startedAt;
  final DateTime? finishedAt;
  final int attachments;
  final String? needsKey;
  final List<Can> can;
  final List<Can> faceId;
  final List<String> cut;
}

class HistoryEntry extends Row {
  HistoryEntry(super.json)
    : id = json['id']! as int,
      at = dateOf(json['at']),
      who = json['who']! as String,
      text = json['text']! as String;

  @override
  final int id;
  final DateTime at;
  final String who;
  final String text;
}

class Attachment extends Row {
  Attachment(super.json)
    : id = json['id']! as int,
      kind = json['kind']! as String,
      title = json['title']! as String,
      at = dateOf(json['at']),
      ref = json['ref'] as String?,
      url = json['url'] as String?,
      file = json['file'] as String?;

  @override
  final int id;
  final String kind;
  final String title;
  final DateTime at;
  final String? ref;
  final String? url;

  /// The path of its file on the Mac.
  final String? file;
}

/// What the Mac's search found.
class Hits extends Model {
  Hits(super.json) : project = json['project'] as String?, hits = listOf(json['hits'], Hit.new);

  final String? project;
  final List<Hit> hits;
}

class Hit extends Model {
  Hit(super.json)
    : kind = json['kind']! as String,
      id = json['id']! as int,
      ref = json['ref'] as String?,
      title = json['title']! as String,
      state = json['state'] as String?,
      project = json['project'] as String?,
      goal = maybe(json['goal'], GoalLink.new),
      issueKind = json['issue_kind'] == null ? null : wordOf(IssueKind.values, json['issue_kind'], IssueKind.unknown),
      score = (json['score']! as num).toDouble();

  final String kind;
  final int id;
  final String? ref;
  final String title;
  final String? state;
  final String? project;
  final GoalLink? goal;
  final IssueKind? issueKind;
  final double score;
}
