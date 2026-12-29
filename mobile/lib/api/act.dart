import 'dart:convert';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../models/json.dart';
import '../models/later.dart';
import '../models/mac.dart';
import '../models/needs.dart' show ReplyFile;
import '../models/work.dart';
import 'call.dart';
import 'read.dart';

enum AnswerWhen { now, morning }

enum Resume { fresh, reopen }

enum AlertKind { question, approve, broken, idle, finished }

/// Which of Apple's push services a token is for. It goes with `APS_ENVIRONMENT` in the Xcode project.
enum PushEnvironment {
  sandbox,
  production;

  static const current = kReleaseMode ? production : sandbox;
}

/// Until when something is put off.
extension type const PutOff._(Json _body) {
  PutOff.minutes(int count) : this._({'mins': count});
  static const tomorrow = PutOff._({'until': 'tomorrow'});

  /// Until the owner is back.
  static const back = PutOff._({'until': 'back'});
  PutOff.after(String goal) : this._({'after_goal': goal});
}

/// When an answer goes out, on the Mac's clock, or null when it went, and the pictures and files that it has there.
typedef HeldReply = ({String? until, List<ReplyFile> files});

/// One thing the owner asked for, made when they tapped. Its `request_id` and body never change, so sending the same
/// one again after a lost connection can't do it twice. Nothing keeps one to send it later.
class Act<T> {
  Act._(
    List<String> path,
    this._value, {
    Json body = const {},
    bool face = false,
    Duration timeout = const Duration(seconds: 30),
  }) : id = newId() {
    call = Call(
      method: 'POST',
      target: Call.path(path),
      // What's null is left out.
      body: utf8.encode(jsonEncode({...body, 'request_id': id}..removeWhere((_, value) => value == null))),
      face: face,
      headers: const {'Content-Type': 'application/json'},
      timeout: timeout,
    );
  }

  /// A file as its bytes. Nothing fits around them, so the rest goes in the query.
  Act._file(this.id, this._value, {required String name, required Uint8List bytes, required String sha256}) {
    call = Call(
      method: 'POST',
      target: Call.query(Call.path(['phone', 'files']), {'request_id': id, 'name': name, 'sha256': sha256}),
      body: bytes,
      sha256: sha256,
      headers: const {'Content-Type': 'application/octet-stream'},
    );
  }

  final String id;
  late final Call call;
  final T Function(Json) _value;

  T value(List<int> body) => readBody(body, _value);

  @visibleForTesting
  T of(Json json) => _value(json);

  // What waits on the owner. `key` is the item's they saw.

  //
  // `files` are pictures and files that were sent, and `keep` those that an answer the Mac held already has. Both are
  // only for a Mac whose `features` has `reply_files`.

  /// Tells when the answer goes out, and with what.
  static Act<HeldReply> answer(
    String task,
    String key,
    String words, {
    AnswerWhen when = AnswerWhen.now,
    List<int>? files,
    List<int>? keep,
  }) => Act._(
    ['tasks', Call.number(task), 'answer'],
    _held,
    body: {'for': key, 'text': words, 'when': when.name, 'files': files, 'keep': keep},
  );

  /// The numbers of the options picked for each question, and the owner's own words beside them. `other` and
  /// `morning` are for a Mac that takes them. It answers once the terminal took them.
  static Act<HeldReply> pick(
    String task,
    String key,
    List<List<int>> picks, {
    List<String?>? other,
    AnswerWhen when = AnswerWhen.now,
    List<int>? files,
    List<int>? keep,
  }) => Act._(
    ['tasks', Call.number(task), 'pick'],
    _held,
    body: {
      'for': key,
      'answers': picks,
      'other': other,
      'when': when == AnswerWhen.now ? null : when.name,
      'files': files,
      'keep': keep,
    },
    timeout: const Duration(seconds: 75),
  );

  /// Drops the answer that waits for work hours, and the question waits on the owner again.
  static Act<void> takeBack(String task, String key) =>
      Act._(['tasks', Call.number(task), 'take-back'], _done, body: {'for': key});

  static Act<void> approveDesign(String task, String key) =>
      Act._(['tasks', Call.number(task), 'design', 'approve'], _done, body: {'for': key});

  static Act<void> changeDesign(String task, String key, String note, {List<int>? files}) => Act._(
    ['tasks', Call.number(task), 'design', 'changes'],
    _done,
    body: {'for': key, 'note': note, 'files': files},
  );

  static Act<void> did(String task, String key, {String? note, List<int>? files}) =>
      Act._(['tasks', Call.number(task), 'did'], _done, body: {'for': key, 'note': note, 'files': files});

  static Act<void> notNeeded(String task, String key, {String? note, List<int>? files}) =>
      _ownerAnswer(task, key, 'not_needed', note, files);

  /// The Mac has an agent look for another way.
  static Act<void> cantDo(String task, String key, {String? note, List<int>? files}) =>
      _ownerAnswer(task, key, 'cant_do', note, files);

  /// `until` is a day, `YYYY-MM-DD`.
  static Act<void> stillWaiting(String task, String key, {String? note, String? until, List<int>? files}) =>
      _ownerAnswer(task, key, 'waiting', note, files, until);

  static Act<void> _ownerAnswer(
    String task,
    String key,
    String answer,
    String? note,
    List<int>? files, [
    String? until,
  ]) => Act._(
    ['tasks', Call.number(task), 'owner-answer'],
    _done,
    body: {'for': key, 'answer': answer, 'note': note, 'until': until, 'files': files},
  );

  /// Undoes "not needed", "can't do" or "done": it waits on the owner again under a new key.
  static Act<void> reopen(String task) => Act._(['tasks', Call.number(task), 'owner-reopen'], _done);

  /// `face` is whether the item's `faceId` lists `continue`.
  static Act<void> continueWave(String goal, int wave, String key, {required bool face}) => Act._(
    ['goals', Call.number(goal), 'waves', '$wave', 'continue'],
    _done,
    body: {'for': key},
    face: face,
  );

  /// `id` is the item's `putOffId`.
  static Act<void> putOff(String id, PutOff until) => Act._(['alerts', id, 'snooze'], _done, body: until._body);
  static Act<void> dismiss(String id) => Act._(['alerts', id, 'dismiss'], _done);

  /// Whether an issue that holds a pull request is fixed before it merges, or goes back to the backlog.
  static Act<void> settleHold(String issue, {required bool approve}) =>
      Act._(['backlog', Call.number(issue), 'critical'], _done, body: {'approve': approve});

  /// Takes back a put-off or a dismissal.
  static Act<void> bringBack(String id) => Act._(['alerts', id, 'restore'], _done);

  /// Tells what the Mac says of it.
  static Act<String?> pullBack(int handled) =>
      Act._(['handled', '$handled', 'pull-back'], (json) => json['said'] as String?);

  // Running work. `at` is a minute on the Mac's clock, `YYYY-MM-DDTHH:MM`. Both tell, in words, when the usage limit
  // makes it wait.

  static Act<String?> run(String goal, {bool? now, String? at, bool? pastLimit}) => Act._(
    ['goals', Call.number(goal), 'run'],
    _limitHint,
    body: {'now': now, 'at': at, 'past_limit': pastLimit},
    face: true,
  );

  static Act<String?> start(String task, {String? at, bool? pastLimit}) => Act._(
    ['tasks', Call.number(task), 'start'],
    _limitHint,
    body: {'mode': 'new', 'at': at, 'past_limit': pastLimit},
    face: true,
  );

  static Act<void> unscheduleGoal(String goal) =>
      Act._(['goals', Call.number(goal), 'run'], _done, body: {'at': 'off'});

  static Act<void> unscheduleTask(String task) =>
      Act._(['tasks', Call.number(task), 'start'], _done, body: {'mode': 'new', 'at': 'off'});

  static Act<void> pause(String goal) => Act._(['goals', Call.number(goal)], _done, body: {'paused': true});

  static Act<void> unpause(String goal) =>
      Act._(['goals', Call.number(goal)], _done, body: {'paused': false}, face: true);

  static Act<void> resume(String task, Resume how) =>
      Act._(['tasks', Call.number(task), 'resume'], _done, body: {'mode': how.name}, face: true);

  static Act<void> tryAgain(String task) => Act._(['tasks', Call.number(task), 'requeue'], _done, face: true);

  /// Tells how many tasks started over.
  static Act<int?> restart(String goal) =>
      Act._(['goals', Call.number(goal), 'restart'], (json) => json['restarted_now'] as int?, face: true);

  /// Tasks and goals, by ref. Tells which tasks stopped and which goals paused.
  static Act<({List<String> tasks, List<String> paused})> stop(List<String> refs) => Act._(
    ['tasks', 'stop'],
    (json) => (tasks: textsOf(json['tasks']), paused: textsOf(json['paused'])),
    body: {'refs': refs},
  );

  // Making things.

  /// `start` runs it, which asks for Face ID. `notBacklog` says it's new although the backlog has something like it.
  /// Tells the number that new work names it by. It goes after an hour when nothing does. The same `id` can't send a
  /// file twice. Only for a Mac whose `features` has `files`, as are the `files` of new work.
  static Act<int> sendFile(String name, Uint8List bytes, {required String sha256, required String id}) =>
      Act._file(id, (json) => (json['file']! as Json)['id']! as int, name: name, bytes: bytes, sha256: sha256);

  /// Takes back a file that nothing names.
  static Act<void> dropFile(int file) => Act._(['phone', 'files', '$file', 'drop'], _done);

  static Act<Made> newTask(
    String title, {
    String? detail,
    required String project,
    String? goal,
    required bool start,
    bool? notBacklog,
    List<int>? files,
  }) => Act._(
    ['tasks'],
    _made,
    body: {
      'title': title,
      'detail': detail,
      'project': project,
      'goal_id': goal == null ? null : int.tryParse(Call.number(goal)),
      'status': start ? null : 'planned',
      'pickup': start ? {'mode': 'new'} : null,
      'not_backlog': notBacklog,
      'files': files,
    },
    face: start,
  );

  static Act<Made> newIdea(String title, {String? detail, required String project, List<int>? files}) =>
      Act._(['ideas'], _made, body: {'title': title, 'detail': detail, 'project': project, 'files': files});

  static Act<Made> newIssue(
    String title,
    IssueKind kind, {
    required String project,
    String? detail,
    List<int>? files,
  }) => Act._(
    ['backlog'],
    _made,
    body: {'title': title, 'kind': kind.name, 'project': project, 'detail': detail, 'files': files},
  );

  /// Makes a backlog item a task, which may start at once.
  static Act<Made> promote(String issue) =>
      Act._(['backlog', Call.number(issue), 'promote'], _made, body: {'where': 'board'}, face: true);

  /// `copy` has attachments of another plan to take along. It and `kind` only go to a Mac whose `features` has
  /// `task_plans`.
  static Act<GoalPlan> planWork(
    String words, {
    required String project,
    required bool run,
    PlanKind? kind,
    List<int> copy = const [],
    List<int>? files,
  }) => Act._(
    ['phone', 'goal-plans'],
    _plan,
    body: {
      'words': words,
      'project': project,
      'run': run,
      'as': kind?.name,
      'copy': copy.isEmpty ? null : copy,
      'files': files,
    },
    face: run,
  );

  /// Plans the same words as the other kind too. The first plan stays until work on one of them begins.
  static Act<GoalPlan> planAs(int id, PlanKind kind) =>
      Act._(['phone', 'goal-plans', '$id', 'plan-as'], _plan, body: {'as': kind.name});

  static Act<GoalPlan> retryPlan(int id, {String? words, required bool run}) =>
      Act._(['phone', 'goal-plans', '$id', 'retry'], _plan, body: {'words': words, 'run': run}, face: run);

  static Act<void> dropPlan(int id) => Act._(['phone', 'goal-plans', '$id', 'drop'], _done);

  /// Changes a task no work has begun on. Only when its `can` has `edit`.
  static Act<void> editTask(
    String task, {
    String? title,
    String? detail,
    String? doneWhen,
    String? project,
    List<int> files = const [],
    List<int> remove = const [],
  }) => Act._(
    ['phone', 'tasks', Call.number(task), 'edit'],
    _done,
    body: {
      'title': title,
      'detail': detail,
      'done_when': doneWhen,
      'project': project,
      'files': files.isEmpty ? null : files,
      'remove': remove.isEmpty ? null : remove,
    },
  );

  static Act<void> dropTask(String task) => Act._(['phone', 'tasks', Call.number(task), 'drop'], _done);

  /// Tells what the goal was planned from.
  static Act<({String words, String project})> dropGoal(String goal) => Act._(
    ['phone', 'goals', Call.number(goal), 'drop'],
    (json) => (words: json['words']! as String, project: json['project']! as String),
  );

  /// Drops the goal and plans it again from the same words, without what its plan check found.
  static Act<GoalPlan> replanGoal(String goal) => Act._(['phone', 'goals', Call.number(goal), 'replan'], _plan);

  static Act<void> restoreGoal(String goal) => Act._(['phone', 'goals', Call.number(goal), 'restore'], _done);

  static Act<void> answerIdea(String idea, {required int round, required String question, required String answer}) =>
      Act._(['ideas', idea, 'answer'], _done, body: {'round': round, 'question': question, 'answer': answer});

  static Act<void> digIdea(String idea, {String? focus, bool? web}) =>
      Act._(['ideas', idea, 'dig'], _done, body: {'focus': focus, 'web': web});

  /// Stops the research. Only for a Mac whose `features` has `stop_research`.
  static Act<void> stopIdea(String idea) => Act._(['ideas', idea, 'stop'], _done);
  static Act<void> planIdea(String idea) => Act._(['ideas', idea, 'plan'], _done);
  static Act<void> shelveIdea(String idea) => Act._(['ideas', idea, 'shelve'], _done);
  static Act<void> dropIdea(String idea) => Act._(['ideas', idea, 'drop'], _done);
  static Act<void> reopenIssue(String issue) => Act._(['backlog', Call.number(issue), 'reopen'], _done);

  static Act<void> dropIssue(String issue, {String? reason}) =>
      Act._(['backlog', Call.number(issue), 'drop'], _done, body: {'reason': reason});

  // Releases.

  /// Cuts it now, or once the tasks and goals in `after` are done.
  static Act<void> cutRelease(String name, {required String project, String? notes, List<String>? after}) => Act._(
    ['releases'],
    _done,
    body: {'name': name, 'project': project, 'notes': notes, 'now': after == null ? true : null, 'after': after},
    face: true,
  );

  static Act<void> cancelRelease({required String project}) =>
      Act._(['releases', 'pending', 'cancel'], _done, body: {'project': project});

  // The Mac and this phone.

  /// `until` is `HH:MM` on the Mac's clock. Null goes back to its usual hours.
  static Act<Hours> workToday({String? until}) =>
      Act._(['hours'], (json) => Hours(json['hours']! as Json), body: {'today_until': until ?? 'off'});

  static Act<Push> push(String token, PushEnvironment environment) => Act._(
    ['phone', 'push'],
    (json) => Push(json['push']! as Json),
    body: {'token': token, 'environment': environment.name},
  );

  static Act<Alerts> alerts(Map<AlertKind, bool> changes) => Act._(
    ['phone', 'alerts'],
    (json) => Alerts(json['alerts']! as Json),
    body: {for (final MapEntry(:key, :value) in changes.entries) key.name: value},
  );

  /// Unpairs this phone.
  static Act<void> leave() => Act._(['phone', 'leave'], _done);

  static void _done(Json _) {}
  static HeldReply _held(Json json) =>
      (until: json['held_until'] as String?, files: maybeList(json['files'], ReplyFile.new) ?? const []);
  static String? _limitHint(Json json) => json['limit_hint'] as String?;
  static Made _made(Json json) => (ref: json['ref']! as String, status: json['status'] as String?);
  static GoalPlan _plan(Json json) => GoalPlan(json['plan']! as Json);

  static final _random = Random.secure();

  /// A random UUID.
  static String newId() {
    final bytes = [for (var i = 0; i < 16; i++) _random.nextInt(256)];
    bytes[6] = bytes[6] & 0x0f | 0x40;
    bytes[8] = bytes[8] & 0x3f | 0x80;
    final hex = [for (final byte in bytes) byte.toRadixString(16).padLeft(2, '0')].join();
    return [(0, 8), (8, 12), (12, 16), (16, 20), (20, 32)].map((part) => hex.substring(part.$1, part.$2)).join('-');
  }
}

typedef Made = ({String ref, String? status});
