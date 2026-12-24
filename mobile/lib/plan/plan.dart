import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../compose/composer.dart';
import '../compose/drafts.dart';
import '../frame/frame.dart';
import '../frame/new_menu.dart';
import '../models/work.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../parts/undo_bar.dart';
import '../screens/compose/compose_page.dart';
import '../screens/plan/plan_page.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'reading.dart';

/// One plan from its first step to the goal it becomes, and what the owner does with it.
class Plan extends ChangeNotifier {
  Plan(this.mac, this._frame, this._place, {int? id, String? goal}) {
    deed.addListener(_tell);
    mac.addListener(_tell);
    if (id != null) _plan = mac.goalPlan(id)..addListener(_planChanged);
    if (goal != null) _read(goal);
    _planChanged();
  }

  final MacStore mac;
  final Frame _frame;

  /// The page it's shown on.
  final Place _place;
  final deed = Deed();
  Detail<GoalPlan>? _plan;
  Detail<Goal>? _goal;
  Listing<TaskRow>? tasks;
  var _steps = const <String>[];
  String? _hint;
  PlanAct? _last;
  var _isOver = false;

  GoalPlan? get plan => _plan?.value;
  Goal? get goal => _goal?.value;

  /// What Claude has done so far, the last of it now. Only what was seen while this was open.
  List<String> get steps => _steps;

  /// Claude's limit will hold the goal that was just run.
  String? get hint => _hint;

  PlanReading get reading => PlanReading(plan, goal, mac);
  bool get isBusy => deed.doing != null;

  /// Nothing can be said of it yet.
  bool get isUnread => goal == null && (_goal != null || plan == null);

  /// The Mac doesn't have it any more.
  bool get isGone => isUnread && !_isMovingOn && _trouble is Refused && (_trouble! as Refused).status == 404;

  /// Its goal goes before the Mac says which plan is next.
  bool get _isMovingOn => isBusy && _last is Replan;

  /// Why there's nothing to show.
  String? get trouble => isUnread && !isGone && !_isMovingOn ? _trouble?.why(mac) : null;
  MacError? get _trouble => _goal == null ? _plan?.trouble : _goal!.trouble;

  /// The plan is read again as it goes: it takes another step, and then it's a goal.
  void _planChanged() {
    if (plan case final now?) {
      if (now.state != GoalPlanState.planning) {
        _steps = const [];
      } else if (now.step case final step? when step != _steps.lastOrNull) {
        _steps = [..._steps, step];
      }
      if (now.goal case final ref? when _goal == null) _read(ref);
    }
    _tell();
  }

  void _read(String ref) {
    _goal = mac.goal(ref)..addListener(_tell);
    tasks = mac.tasks(goal: ref)..addListener(_tell);
  }

  Future<void> refresh() => Future.wait([?_plan?.refresh(), ?_goal?.refresh(), ?tasks?.refresh()]);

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
    // Its answer was lost: the same again can't do it twice. A goal can only be dropped once, whatever's next.
    final isSame = deed.failure != null && (identical(act, _last) || act is DropGoal && _last is DropGoal);
    _last = act;
    _hint = null;
    if (isSame) return deed.again();
    final ref = goal?.ref ?? '', id = plan?.id ?? 0;
    await switch (act) {
      StopPlanning() => _ask(Doing.stopPlanning, Act.dropPlan(id), (_) => _write(isRetry: false)),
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
      DropGoal() => _drop(ref),
      ChangeWords() => null,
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
    final name = goal?.name ?? 'The goal', runs = plan?.wantedRun ?? false;
    await _ask(Doing.drop, Act.dropGoal(ref), (from) {
      final startsOver = _last is DropGoal && (_last! as DropGoal).startsOver && !_isOver;
      _frame.close(_place);
      if (startsOver) {
        _compose(Writing(words: from.words, mac: mac.id, project: from.project, runs: runs));
      } else {
        _offerBack(Act.restoreGoal(ref), '${quoted(name)} dropped', 'Undo');
      }
    });
    await _forgetIfGone();
  }

  /// It may have been run or dropped from somewhere else.
  Future<void> _forgetIfGone() async {
    if (deed.failure == null || _isOver) return;
    await _goal?.refresh();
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
    final plan = this.plan;
    if (plan == null) return;
    final writing = Writing(
      words: plan.words,
      mac: mac.id,
      project: plan.project,
      runs: plan.wantedRun,
      retries: isRetry ? plan.id : null,
    );
    if (!isRetry) _frame.close(_place);
    _compose(writing);
  }

  void _compose(Writing writing) {
    final draft = _frame.drafts.at(NewThing.goal, writing.spot);
    if (!_isOver) return _frame.push(NewPlace(draft, bringing: Bringing(NewThing.goal, writing)));
    // Its page was left meanwhile. The words are kept for the project's next goal.
    if (!draft.writing.hasWords) _frame.drafts.keep(draft, writing);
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
  }

  void _tell() {
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    mac.removeListener(_tell);
    deed.dispose();
    _plan?.dispose();
    _goal?.dispose();
    tasks?.dispose();
    super.dispose();
  }
}
