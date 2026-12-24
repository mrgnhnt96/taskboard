import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../api/read.dart';
import '../compose/attached.dart';
import '../compose/composer.dart';
import '../compose/drafts.dart';
import '../frame/frame.dart';
import '../frame/new_menu.dart';
import '../models/work.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../needs/held.dart';
import '../parts/undo_bar.dart';
import '../screens/compose/compose_page.dart';
import '../screens/plan/plan_page.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'reading.dart';

/// One plan from its first step to the goal or the task it becomes, and what the owner does with it.
class Plan extends ChangeNotifier {
  Plan(this.mac, this._frame, this._place) {
    deed.addListener(_tell);
    mac.addListener(_tell);
    if (_place.plan case final id?) _readPlan(id);
    if (_place.ref case final ref?) _read(ref);
    _planChanged();
    _madeChanged();
  }

  final MacStore mac;
  final Frame _frame;

  /// The page it's shown on.
  final PlanPlace _place;
  final deed = Deed();
  Detail<GoalPlan>? _plan;
  Detail<Goal>? _goal;
  Detail<Task>? _task;

  /// The goal's tasks.
  Listing<TaskRow>? tasks;

  /// What was sent with the words, and what the task has of it now.
  Listing<Attachment>? _sent, _attached;

  /// Texts that came cut short, read to their end.
  final _wholes = <_Cut, String>{};
  final _completing = <_Cut>{};
  var _steps = const <String>[];
  String? _hint;
  PlanAct? _last;
  var _isOver = false;

  GoalPlan? get plan => _plan?.value;
  Goal? get goal => _goal?.value;
  Task? get task => _task?.value;
  MadeFrom? get _from => task?.plan ?? goal?.plan;

  /// What the owner wrote, or null when it wasn't planned from a prompt.
  String? get words => switch ((plan, _from)) {
    (GoalPlan(:final id, :final words), _) || (_, MadeFrom(:final id, :final words)) => _whole((
      of: 'plan:$id',
      field: 'words',
      text: words,
    )),
    _ => null,
  };

  String get detail => _ofTask('detail', task?.detail);
  String get doneWhen => _ofTask('done_when', task?.doneWhen);
  Listing<Attachment>? get attachments => task == null ? _sent : _attached;

  /// The other plan of the same words. There's one of each kind at most.
  OtherPlan? get other => plan?.other;

  /// What Claude has done so far, the last of it now. Only what was seen while this was open.
  List<String> get steps => _steps;

  /// Claude's limit will hold the goal that was just run.
  String? get hint => _hint;

  PlanReading get reading => PlanReading(plan, goal, mac, task: task);
  bool get isBusy => deed.doing != null;

  /// Nothing can be said of it yet.
  bool get isUnread => goal == null && task == null && (_goal != null || _task != null || plan == null);

  /// It can be planned as the other kind too, or it is already.
  bool get canPlanOther => switch (plan) {
    null => false,
    GoalPlan(other: _?) => const [PlanStage.ready, PlanStage.blocked, PlanStage.stopped].contains(reading.stage),
    _ => mac.plansTasks && reading.canDrop,
  };

  /// What it's planned as.
  PlanKind get kind => switch (plan) {
    GoalPlan(:final ref?) => PlanKind.of(ref),
    GoalPlan(:final kind) => kind,
    null => task == null ? PlanKind.goal : PlanKind.task,
  };

  /// All of its words are here, so none are lost by changing them.
  bool get canEdit => _completing.isEmpty && !_hasCut;
  bool get _hasCut => [..._cutOfTask, ..._cutOfPlan].any((one) => !_wholes.containsKey(one));

  /// The Mac doesn't have it any more.
  bool get isGone => isUnread && !_isMovingOn && _trouble is Refused && (_trouble! as Refused).status == 404;

  /// It goes before the Mac says which plan is next.
  bool get _isMovingOn => isBusy && (_last is Replan || _last is StopPlanning);

  /// Why there's nothing to show.
  String? get trouble => isUnread && !isGone && !_isMovingOn ? _trouble?.why(mac) : null;
  MacError? get _trouble => (_task ?? _goal ?? _plan)?.trouble;

  /// The plan is read again as it goes: it takes another step, and then it's a goal or a task.
  void _planChanged() {
    if (plan case final now?) {
      if (now.state != GoalPlanState.planning) {
        _steps = const [];
        // There's nothing left to stop.
        if (_place.undo case final undo?) scheduleMicrotask(() => _frame.drop(undo));
      } else if (now.step case final step? when step != _steps.lastOrNull) {
        _steps = [..._steps, step];
      }
      if (now.ref case final ref? when _goal == null && _task == null) _read(ref);
      if (now.attachments > 0) _sent ??= mac.attachments('plan:${now.id}');
    }
    _complete(_cutOfPlan);
    _tell();
  }

  void _madeChanged() {
    if (_from case final from? when _plan == null) _readPlan(from.id);
    if (task case final task? when task.attachments > 0) _attached ??= mac.attachments(task.ref);
    _complete(_cutOfTask);
    _tell();
  }

  void _readPlan(int id) => _plan = mac.goalPlan(id)..addListener(_planChanged);

  void _read(String ref) {
    if (PlanKind.of(ref) == PlanKind.task) {
      _task = mac.task(ref)..addListener(_madeChanged);
    } else {
      _goal = mac.goal(ref)..addListener(_madeChanged);
      tasks = mac.tasks(goal: ref)..addListener(_tell);
    }
  }

  Future<void> refresh() => Future.wait([
    for (final one in [_plan, _goal, _task, tasks, _sent, _attached]) ?one?.refresh(),
  ]);

  // Long texts

  String _whole(_Cut one) => _wholes[one] ?? one.text;

  String _ofTask(String field, String? text) => _whole((of: task?.ref ?? '', field: field, text: text ?? ''));

  List<_Cut> get _cutOfPlan => [
    if (plan case GoalPlan(:final id, :final words, :final cut) when cut.contains('words'))
      (of: 'plan:$id', field: 'words', text: words),
  ];

  List<_Cut> get _cutOfTask => [
    if (task case Task(:final ref, :final detail, :final doneWhen, :final cut))
      for (final (field, text) in [('detail', detail), ('done_when', doneWhen)])
        if (cut.contains(field)) (of: ref, field: field, text: text ?? ''),
  ];

  /// Reads the rest of them. What can't be read now is tried again when the page is.
  void _complete(List<_Cut> all) {
    for (final one in all) {
      if (!_wholes.containsKey(one) && _completing.add(one)) _readOn(one).ignore();
    }
  }

  Future<void> _readOn(_Cut one) async {
    try {
      final whole = StringBuffer(one.text);
      // Counted in characters as the Mac counts them, which isn't how Dart does.
      int? next = one.text.runes.length;
      while (next != null) {
        final more = await mac.read(Read.text(of: one.of, field: one.field, from: next));
        whole.write(more.text);
        next = more.next;
      }
      _wholes[one] = whole.toString();
    } on MacError {
      // The page says when its Mac can't be reached.
    } finally {
      _completing.remove(one);
      _tell();
    }
  }

  /// The tasks of one step. A small plan has no steps, and those outside them are all its tasks.
  List<TaskRow> tasksIn(int wave) => [
    for (final task in tasks?.rows ?? const <TaskRow>[])
      if (task.wave == wave) task,
  ];

  List<TaskRow> get looseTasks {
    final waves = {for (final wave in goal?.waves ?? const <Wave>[]) wave.wave};
    return [
      for (final task in tasks?.rows ?? const <TaskRow>[])
        if (!waves.contains(task.wave)) task,
    ];
  }

  Future<void> act(PlanAct act) async {
    if (isBusy) return;
    if (act is ChangeWords) return _write(isRetry: true);
    if (act is EditTask) return _edit();
    if (act is PlanOther && other != null) return _goTo(other!);
    // Its answer was lost: the same again can't do it twice. It can only be dropped once, whatever's next.
    final isSame = deed.failure != null && (identical(act, _last) || act is DropPlanned && _last is DropPlanned);
    _last = act;
    _hint = null;
    if (isSame) return deed.again();
    final ref = goal?.ref ?? '', id = plan?.id ?? 0;
    await switch (act) {
      StopPlanning() => _ask(
        Doing.stopPlanning,
        Act.dropPlan(id),
        // The first plan of the same words is still there.
        (_) => other == null ? _write(isRetry: false) : _goTo(other!),
      ),
      PlanAgain() => _ask(Doing.plan, Act.retryPlan(id, run: plan?.wantedRun ?? false), (_) => _reread()),
      RunPlan(:final now, :final at, :final pastLimit) => _ask(
        Doing.run,
        Act.run(ref, now: now, at: at, pastLimit: pastLimit),
        (hint) {
          _hint = hint;
          _reread();
        },
      ),
      DontRun() => _ask(Doing.unschedule, Act.unscheduleGoal(ref), (_) => _reread()),
      Replan() => _replan(ref),
      StartTask() => _ask(Doing.start, Act.start(task?.ref ?? ''), (_) => _reread()),
      PlanOther() => _planOther(id),
      DropPlanned() => task == null ? _drop(ref) : _dropTask(task!),
      ChangeWords() || EditTask() => null,
    };
  }

  Future<void> again() async => switch (_last) {
    final last? => act(last),
    null => null,
  };

  Future<void> _ask<T>(Doing doing, Act<T> action, void Function(T) then) => deed.ask(
    doing,
    action,
    mac,
    then: (value) {
      Haptic.sent.play();
      then(value);
    },
  );

  Future<void> _drop(String ref) async {
    // The Mac may say the goal is gone before it answers, so its name is kept from now.
    final name = goal?.name ?? 'The goal', again = _again;
    await _ask(Doing.drop, Act.dropGoal(ref), (from) {
      final startsOver = _startsOver;
      _frame.close(_place);
      if (startsOver) {
        _compose(again.copyWith(words: from.words, project: from.project));
      } else {
        _offerBack(Act.restoreGoal(ref), '${quoted(name)} dropped', 'Undo');
      }
    });
    await _forgetIfGone();
  }

  /// The Mac can't bring a task back. Its words can be planned again.
  Future<void> _dropTask(Task task) async {
    final again = _again;
    await _ask(Doing.drop, Act.dropTask(task.ref), (_) {
      final startsOver = _startsOver;
      _frame.close(_place);
      if (startsOver) return _compose(again);
      final frame = _frame, words = '${quoted(task.title)} dropped';
      frame.offer(
        again.hasWords ? Undo(words, verb: 'Plan it again', act: () => _writeIn(frame, again)) : Undo(words),
      );
    });
    await _forgetIfGone();
  }

  bool get _startsOver => switch (_last) {
    DropPlanned(:final startsOver) => startsOver && !_isOver,
    _ => false,
  };

  /// It may have been run or dropped from somewhere else.
  Future<void> _forgetIfGone() async {
    if (deed.failure == null || _isOver) return;
    await (_task ?? _goal)?.refresh();
    if (!_isOver && isGone) deed.forget();
  }

  void _offerBack(Act<void> action, String words, String verb) {
    final Plan(:mac, _frame: frame, _place: place) = this;
    Future<void> bringBack() async {
      try {
        await mac.perform(action);
        Haptic.sent.play();
        frame.push(place);
      } on MacError catch (error) {
        Haptic.refused.play();
        if (error.why(mac) case final why?) _offerBack(action, 'Not brought back. $why', 'Try again');
      }
    }

    frame.offer(Undo(words, verb: verb, act: () => bringBack().ignore()));
  }

  /// Back to the words. A plan that failed is tried again with them; one that was stopped is gone, and its page with it.
  void _write({required bool isRetry}) {
    if (plan == null) return;
    final writing = _again.copyWith(retries: isRetry ? () => plan!.id : null);
    if (!isRetry) _frame.close(_place);
    _compose(writing);
  }

  /// Its words as they were sent, to be planned anew with what was attached to them.
  Writing get _again => Writing(
    words: words ?? '',
    mac: mac.id,
    project: plan?.project ?? task?.project ?? goal?.project,
    runs: plan?.wantedRun ?? false,
    plan: switch (plan?.kind) {
      PlanKind.unknown || null => PlanKind.auto,
      final kind => kind,
    },
    hadAttached: _sent?.rows.length ?? 0,
    attached: _there(_sent),
  );

  List<Attached> _there(Listing<Attachment>? list) => [
    for (final one in list?.rows ?? const <Attachment>[]) Attached.there(one, mac.id),
  ];

  void _compose(Writing writing) {
    if (!_isOver) return _writeIn(_frame, writing);
    // Its page was left meanwhile. The words are kept for the project's next prompt.
    final draft = _frame.drafts.at(NewThing.prompt, writing.spot);
    if (draft.writing.isEmpty) _frame.drafts.keep(draft, writing);
  }

  static void _writeIn(Frame frame, Writing writing) => frame.push(
    NewPlace(frame.drafts.at(NewThing.prompt, writing.spot), bringing: Bringing(NewThing.prompt, writing)),
  );

  /// The task is changed in place. Its page is under the one it's written on, and starts it from there.
  void _edit() {
    final task = this.task;
    if (task == null || !canEdit) return;
    void saved({required bool starts}) {
      _reread();
      if (starts && !_isOver) act(const StartTask()).ignore();
    }

    final attached = _there(_attached);
    _frame.push(
      NewPlace.edit(Editing(mac, task, detail: detail, doneWhen: doneWhen, attached: attached, saved: saved)),
    );
  }

  // Both ways

  void _goTo(OtherPlan other) {
    if (_place.undo case final undo?) _frame.drop(undo);
    _frame.turn(_place, PlanPlace(mac.id, other.id));
  }

  /// The first plan stays until one of the two is run.
  Future<void> _planOther(int id) => _ask(Doing.plan, Act.planAs(id, kind.other), (next) {
    final Plan(:mac, _frame: frame) = this;
    late final PlanPlace place;
    final undo = Undo(
      'Planning it as ${next.kind == PlanKind.task ? 'one task' : 'a goal'}',
      act: () => _back(frame, mac, from: place, to: id),
    );
    place = PlanPlace(mac.id, next.id, undo: undo);
    frame
      ..turn(_place, place)
      ..offer(undo);
  });

  /// From the second plan of some words to the first. The second is still being made, and that stops.
  static void _back(Frame frame, MacStore mac, {required PlanPlace from, required int to}) {
    final first = PlanPlace(mac.id, to);
    if (FrameTab.values.any((tab) => frame.openIn(tab).any((open) => identical(open.place, from)))) {
      frame.turn(from, first);
    } else {
      frame.push(first);
    }
    final action = Act.dropPlan(from.plan!);
    Future<void> stop() async {
      try {
        await mac.perform(action);
        Haptic.sent.play();
      } on MacError catch (error) {
        Haptic.refused.play();
        if (error.why(mac) case final why?) {
          final words = 'Not stopped. $why';
          frame.offer(
            error is Refused ? Undo(words) : Undo(words, verb: 'Try again', act: () => stop().ignore()),
          );
        }
      }
    }

    stop().ignore();
  }

  /// It's another plan from here on, which becomes another goal.
  Future<void> _replan(String ref) async {
    await _ask(Doing.plan, Act.replanGoal(ref), (next) => _frame.turn(_place, PlanPlace(mac.id, next.id)));
    await _forgetIfGone();
  }

  void _reread() {
    if (_isOver) return;
    _plan?.refresh().ignore();
    _goal?.refresh().ignore();
    _task?.refresh().ignore();
  }

  void _tell() {
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    mac.removeListener(_tell);
    deed.dispose();
    for (final one in [_plan, _goal, _task, tasks, _sent, _attached]) {
      one?.dispose();
    }
    super.dispose();
  }
}

/// A text that came cut short: whose it is, its name there, and how it starts.
typedef _Cut = ({String of, String field, String text});
