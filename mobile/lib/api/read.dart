import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../models/json.dart';
import '../models/later.dart';
import '../models/mac.dart';
import '../models/needs.dart';
import '../models/releases.dart';
import '../models/shared.dart';
import '../models/work.dart';
import 'call.dart';
import 'mac_error.dart';

/// Reads an answer's body, or throws [Trouble.unreadable].
T readBody<T>(List<int> body, T Function(Json) read) {
  try {
    return read(jsonDecode(utf8.decode(body)) as Json);
  } on Object {
    throw Trouble.unreadable;
  }
}

/// Something to read from a Mac.
class Read<T> {
  Read(String path, this._value, [Map<String, String?> query = const {}]) : target = Call.query(path, query);

  final String target;
  final T Function(Json) _value;

  Call get call => Call(target: target);
  T value(List<int> body) => readBody(body, _value);

  @visibleForTesting
  T of(Json json) => _value(json);

  static final mac = Read(Call.path(['phone', 'mac']), Mac.new);
  static final me = Read(Call.path(['phone', 'me']), Me.new);
  static Read<Goal> goal(String ref) => Read(Call.path(['phone', 'goals', Call.number(ref)]), Goal.new);
  static Read<GoalPlan> goalPlan(int id) => Read(Call.path(['phone', 'goal-plans', '$id']), GoalPlan.new);
  static Read<Task> task(String ref) => Read(Call.path(['phone', 'tasks', Call.number(ref)]), Task.new);
  static Read<Idea> idea(String ref) => Read(Call.path(['phone', 'ideas', ref]), Idea.new);
  static Read<Issue> issue(String ref) => Read(Call.path(['phone', 'backlog', Call.number(ref)]), Issue.new);

  /// `ref` is a release's, or `unreleased` with its project.
  static Read<Release> release(String ref, {String? project}) =>
      Read(Call.path(['phone', 'releases', ref]), Release.new, {'project': project});

  /// The rest of a text named in an answer's `cut`. `of` is a ref, a needs item's key or `plan:7`.
  static Read<MoreText> text({required String of, required String field, required int from}) =>
      Read(Call.path(['phone', 'text']), MoreText.new, {'of': of, 'field': field, 'from': '$from'});

  static Read<Releases> releases({required String project, int limit = 30, int? before}) =>
      Read(Call.path(['releases']), Releases.new, {'project': project, 'limit': '$limit', 'before': before?.toString()});

  static Read<Paged<Handled>> handled({String? project, int limit = 30, String? before}) => Read(
    Call.path(['handled']),
    (json) => Paged.from(json, Handled.new),
    {'project': project, 'limit': '$limit', 'before': before},
  );

  static Read<Hits> search(String words, {String? kind, String? project, int limit = 30}) =>
      Read(Call.path(['search']), Hits.new, {'q': words, 'kind': kind, 'project': project, 'limit': '$limit'});
}

/// A list read a page at a time.
class ListRead<T extends Row> {
  const ListRead(this._path, this._item, [this._query = const {}]);

  final String _path;
  final T Function(Json) _item;
  final Map<String, String?> _query;

  Read<Paged<T>> page({String? cursor, int? limit}) =>
      Read(_path, (json) => Paged.from(json, _item), {..._query, 'limit': limit?.toString(), 'cursor': cursor});

  static final projects = ListRead(Call.path(['phone', 'projects']), Project.new);

  static ListRead<NeedsItem> needs({bool later = false, String? project}) =>
      ListRead(Call.path(['phone', 'needs']), NeedsItem.new, {'later': later ? '1' : null, 'project': project});

  /// Those the owner answered for when work hours start.
  static final held = ListRead(Call.path(['phone', 'needs', 'held']), NeedsItem.new);
  static final closed = ListRead(Call.path(['phone', 'needs', 'closed']), ClosedTodo.new);

  static ListRead<GoalRow> goals(GoalState state, {String? project}) =>
      ListRead(Call.path(['phone', 'goals']), GoalRow.new, {'state': wordFor(state), 'project': project});

  static final goalPlans = ListRead(Call.path(['phone', 'goal-plans']), GoalPlan.new);

  /// `goal` is a goal's ref, or `none` for tasks outside goals. The last three only go with a goal, to a Mac whose
  /// `features` has `goal_filters`.
  static ListRead<TaskRow> tasks({
    String? goal,
    TaskState? state,
    String? project,
    Set<TaskGroup>? groups,
    String? words,
    int? wave,
  }) => ListRead(Call.path(['phone', 'tasks']), TaskRow.new, {
    'goal': goal,
    'state': state?.name,
    'project': project,
    'group': groups?.map((group) => group.name).join(','),
    'q': words,
    'wave': wave?.toString(),
  });

  static ListRead<HistoryEntry> history({required String of}) =>
      ListRead(Call.path(['phone', 'history']), HistoryEntry.new, {'of': of});

  static ListRead<Attachment> attachments({required String of}) =>
      ListRead(Call.path(['phone', 'attachments']), Attachment.new, {'of': of});

  static ListRead<IdeaRow> ideas({String? project, IdeaState? state}) => ListRead(
    Call.path(['phone', 'ideas']),
    IdeaRow.new,
    {'project': project, 'state': state == null ? null : wordFor(state)},
  );

  static ListRead<IssueRow> backlog({String? project, IssueKind? kind}) =>
      ListRead(Call.path(['phone', 'backlog']), IssueRow.new, {'project': project, 'kind': kind?.name});

  static ListRead<ReleaseWork> work({required String of, String? project}) =>
      ListRead(Call.path(['phone', 'releases', of, 'work']), ReleaseWork.new, {'project': project});
}
