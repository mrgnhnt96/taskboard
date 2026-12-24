import 'dart:math';

import 'package:clock/clock.dart';

import '../models/mac.dart';
import '../models/shared.dart';
import '../models/work.dart';
import '../needs/back.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';
import '../work/task_standing.dart';

/// Something the owner can do with a plan.
sealed class PlanAct {
  const PlanAct();
}

class StopPlanning extends PlanAct {
  const StopPlanning();
}

class ChangeWords extends PlanAct {
  const ChangeWords();
}

class PlanAgain extends PlanAct {
  const PlanAgain();
}

/// Plans the goal again from the same words, to mend what its check found.
class Replan extends PlanAct {
  const Replan();
}

class RunPlan extends PlanAct {
  const RunPlan({this.now, this.at, this.pastLimit});

  /// Although it's outside work hours.
  final bool? now;

  /// At this minute on the Mac's clock.
  final String? at;

  /// Although Claude's limit is nearly used.
  final bool? pastLimit;
}

class DontRun extends PlanAct {
  const DontRun();
}

class StartTask extends PlanAct {
  const StartTask();
}

/// Changes the planned task itself.
class EditTask extends PlanAct {
  const EditTask();
}

/// Plans the same words as the other kind, or goes to that plan when there is one.
class PlanOther extends PlanAct {
  const PlanOther();
}

/// Drops the goal or the task, which can only be done once.
class DropPlanned extends PlanAct {
  const DropPlanned({this.startsOver = false});

  /// Its words are written again.
  final bool startsOver;
}

enum PlanStage {
  planning,
  stopped,
  checking,
  ready,
  blocked,
  scheduled,
  held,
  running,

  /// Work on it is further than its plan.
  past,
}

class PlanButton {
  const PlanButton(this.words, this.id, this.act, {this.isMain = false, this.needsFace = false});

  final String words;
  final String id;
  final PlanAct act;
  final bool isMain;
  final bool needsFace;
}

/// One of Claude's limits that may stop a goal halfway.
class PlanLimit {
  const PlanLimit(this.name, this.pct, this.resets, this.when);

  final String name;
  final int pct;

  /// When it's used again from nothing: a minute on the Mac's clock, and in words.
  final String resets;
  final String when;

  String get words => 'Claude’s $name limit is $pct% used. It resets $when.';
}

/// The owner asked for it to run at once, whatever became of that.
extension Wanted on GoalPlan {
  bool get wantedRun => run || runDropped != null;
}

/// A plan as its page shows it, out of what the Mac says of the plan, the goal or the task it became, and its own hours
/// and limits.
class PlanReading {
  const PlanReading._(
    this.stage,
    this.state,
    this.glyph,
    this.tone, {
    this.buttons = const [],
    this.canDrop = false,
    this.canStartOver = false,
    this.limit,
    this.dropped,
  });

  factory PlanReading(GoalPlan? plan, Goal? goal, MacStore on, {Task? task}) {
    if (task ?? plan?.row case final task?) return _planned(task, on);
    if (goal == null) return _unplanned(plan);
    final now = on.onItsClock(clock.now()), mac = on.mac;
    String? when(String? minute) => switch (minuteOf(minute)) {
      final at? => nextWords(at, now: now),
      null => null,
    };
    final canRun = goal.can.contains(Can.run), canDrop = goal.can.contains(Can.drop);
    // Outside work hours the board holds a run until they start, unless it's told not to.
    final isShut = switch (mac?.hours) {
      Hours(on: true, open: false) => true,
      _ => false,
    };
    final anyway = isShut ? true : null;
    PlanButton runNow({bool? pastLimit}) => PlanButton(
      'Run now',
      'run',
      RunPlan(now: anyway, pastLimit: pastLimit),
      isMain: true,
      needsFace: true,
    );

    if (goal.failed > 0 || goal.needs > 0 || goal.state == GoalState.finished || goal.paused) {
      final (state, glyph, tone) = switch (goal) {
        GoalRow(state: GoalState.finished) => ('Done', Glyph.tick, Tone.done),
        GoalRow(paused: true) => ('Paused', Glyph.pause, Tone.idle),
        GoalRow(:final failed) when failed > 0 => ('Stopped', Glyph.stop, Tone.failed),
        _ => ('Needs you', Glyph.needs, Tone.needs),
      };
      return PlanReading._(PlanStage.past, state, glyph, tone);
    }
    if (when(goal.startAt) case final start?) {
      return PlanReading._(
        PlanStage.scheduled,
        'Runs $start',
        Glyph.clock,
        Tone.idle,
        buttons: [
          if (goal.can.contains(Can.unschedule)) const PlanButton('Don’t run it', 'dont-run', DontRun()),
          if (canRun) runNow(pastLimit: true),
        ],
      );
    }
    if (goal.state == GoalState.running) {
      if (!isShut || goal.active > 0 || goal.done > 0) {
        return const PlanReading._(PlanStage.running, 'Running', Glyph.goals, Tone.working);
      }
      final opens = when(mac?.hours.nextOpen);
      return PlanReading._(
        PlanStage.held,
        opens == null ? 'Waits for work hours' : 'Runs $opens',
        Glyph.clock,
        Tone.idle,
        buttons: [
          if (canRun)
            const PlanButton('Run it anyway', 'run-anyway', RunPlan(now: true, pastLimit: true), needsFace: true),
        ],
      );
    }
    // The check is "done" when it found problems, and "failed" when it couldn't be made.
    if (goal.planCheck case PlanCheck(:final problems) when problems.isNotEmpty) {
      return PlanReading._(
        PlanStage.blocked,
        'Can’t run yet',
        Glyph.stop,
        Tone.failed,
        canDrop: canDrop,
        buttons: [
          if (canDrop) const PlanButton('Change the words', 'change-words', DropPlanned(startsOver: true)),
          if (goal.can.contains(Can.replan)) const PlanButton('Plan it again', 'plan-again', Replan(), isMain: true),
        ],
      );
    }
    final isChecking = goal.planCheck?.state == 'running';
    // It runs by itself once the check is through.
    final runsItself = isChecking && (plan?.run ?? false);
    final limit = canRun && !runsItself ? _limit(on, when) : null;
    final opens = isShut ? mac?.hours.nextOpen : null, start = when(opens);
    return PlanReading._(
      isChecking ? PlanStage.checking : PlanStage.ready,
      isChecking ? 'Checking the plan' : 'Plan ready',
      isChecking ? Glyph.clock : Glyph.goals,
      isChecking ? Tone.working : Tone.needs,
      dropped: plan?.runDropped,
      canDrop: canDrop && !isChecking,
      canStartOver: canDrop && !isChecking,
      limit: limit,
      buttons: [
        if (canRun && !runsItself)
          if (limit != null) ...[
            PlanButton('Run it anyway', 'run-anyway', RunPlan(now: anyway, pastLimit: true), needsFace: true),
            PlanButton('Run ${limit.when}', 'run-at', RunPlan(at: limit.resets), isMain: true, needsFace: true),
          ] else ...[
            if (start != null) PlanButton('Run $start', 'run-at', RunPlan(at: opens), needsFace: true),
            runNow(),
          ],
      ],
    );
  }

  static PlanReading _planned(TaskRow task, MacStore on) {
    final can = task is Task ? task.can : const <Can>[], stage = TaskStage.of(task);
    switch (stage) {
      case TaskStage.planned:
        return PlanReading._(
          PlanStage.ready,
          'Task ready',
          Glyph.task,
          Tone.needs,
          canDrop: can.contains(Can.drop),
          canStartOver: can.contains(Can.drop),
          buttons: [
            if (can.contains(Can.edit)) const PlanButton('Edit', 'edit', EditTask()),
            if (can.contains(Can.start))
              const PlanButton('Start now', 'start', StartTask(), isMain: true, needsFace: true),
          ],
        );
      case TaskStage.working || TaskStage.starting:
        return const PlanReading._(PlanStage.running, 'Running', Glyph.task, Tone.working);
      case _:
        final (:words, :glyph, :tone) = stage.look(task, on);
        return PlanReading._(PlanStage.past, words, glyph, tone);
    }
  }

  static PlanReading _unplanned(GoalPlan? plan) => switch (plan?.state) {
    GoalPlanState.failed => PlanReading._(
      PlanStage.stopped,
      'Planning stopped',
      Glyph.stop,
      Tone.failed,
      buttons: [
        const PlanButton('Change the words', 'change-words', ChangeWords()),
        PlanButton('Plan again', 'plan-again', const PlanAgain(), isMain: true, needsFace: plan!.wantedRun),
      ],
    ),
    final state => PlanReading._(
      PlanStage.planning,
      'Planning',
      Glyph.clock,
      Tone.working,
      buttons: [
        if (state == GoalPlanState.planning) const PlanButton('Stop planning', 'stop-planning', StopPlanning()),
      ],
    ),
  };

  /// A limit this full may stop a goal halfway.
  static const _nearlyUsed = 90.0;
  static const _limitNames = {'five_hour': '5-hour', 'seven_day': 'weekly'};

  /// The nearly used limit that takes longest to reset.
  static PlanLimit? _limit(MacStore on, String? Function(String?) when) {
    (Usage, DateTime)? longest;
    for (final one in on.mac?.usage ?? const <Usage>[]) {
      final resets = one.resetsAt;
      if (one.pct < _nearlyUsed || resets == null || !resets.isAfter(clock.now())) continue;
      if (longest == null || resets.isAfter(longest.$2)) longest = (one, resets);
    }
    if (longest == null) return null;
    final (one, resets) = longest;
    final minute = _minuteAfter(on.onItsClock(resets)), words = when(minute);
    return words == null
        ? null
        : PlanLimit(_limitNames[one.key] ?? one.label, min(100, one.pct.round()), minute, words);
  }

  /// The first whole minute that isn't before `at`, as the board writes it: `2026-12-21T23:20`.
  static String _minuteAfter(DateTime at) {
    final isWhole = at.second == 0 && at.millisecond == 0 && at.microsecond == 0;
    final up = DateTime.utc(at.year, at.month, at.day, at.hour, at.minute + (isWhole ? 0 : 1));
    return up.toIso8601String().substring(0, 16);
  }

  final PlanStage stage;
  final String state;
  final Glyph glyph;
  final Tone tone;
  final List<PlanButton> buttons;

  /// Behind its ··· button.
  final bool canDrop;
  final bool canStartOver;
  final PlanLimit? limit;

  /// Why a goal that was to run at once didn't.
  final String? dropped;
}
