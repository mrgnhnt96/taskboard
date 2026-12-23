import '../models/needs.dart';
import '../models/work.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';
import 'look.dart';
import 'start_time.dart';

enum GoalStage {
  failed,
  closed,
  needs,
  design,
  review,
  working,
  held,
  waiting,
  starting,
  paused,
  part,
  ready,
  scheduled,
  done;

  GoalGroup get group => switch (this) {
    failed || closed || needs || design || review => GoalGroup.stuck,
    working || held || waiting || starting || paused || part => GoalGroup.running,
    ready || scheduled => GoalGroup.ready,
    done => GoalGroup.finished,
  };
}

/// How the Goals tab groups goals, in its order.
enum GoalGroup {
  stuck('Stuck'),
  running('Running'),
  ready('Ready to start'),
  finished('Finished');

  const GoalGroup(this.title);

  final String title;
}

String tasksWords(int count) => count == 1 ? '1 task' : '$count tasks';

/// How a goal stands: what holds it up most, or how far it is.
class GoalStanding {
  const GoalStanding._(this.goal, this.stage, this.item);

  /// `needs` is everything that waits on the owner on the goal's Mac, or null while that isn't known.
  factory GoalStanding(GoalRow goal, {List<NeedsItem>? needs}) {
    final mine = [
      for (final item in needs ?? const <NeedsItem>[])
        if ((item.goal?.ref ?? item.ref) == goal.ref) item,
    ];
    NeedsItem? first(Set<NeedsKind> kinds) => mine.where((item) => kinds.contains(item.kind)).firstOrNull;
    final failed = first(const {NeedsKind.failed}), lost = first(const {NeedsKind.lost});
    final asks = first(const {NeedsKind.question, NeedsKind.todo}), design = first(const {NeedsKind.design});
    final stop = first(const {NeedsKind.stage});
    // A task that failed and was left behind no longer holds its goal up.
    final hasFailed = goal.failed > 0 && (needs == null || goal.paused || stop != null);
    final (stage, item) = switch (goal) {
      GoalRow(state: GoalState.finished) => (GoalStage.done, null),
      _ when failed != null => (GoalStage.failed, failed),
      _ when hasFailed => (GoalStage.failed, stop),
      _ when lost != null => (GoalStage.closed, lost),
      _ when asks != null => (GoalStage.needs, asks),
      _ when design != null => (GoalStage.design, design),
      _ when stop != null => (GoalStage.review, stop),
      GoalRow(needs: > 0) => (GoalStage.needs, null),
      GoalRow(paused: true) => (GoalStage.paused, null),
      GoalRow(active: > 0) => (GoalStage.working, null),
      GoalRow(:final stuck?) when isAboutLimit(stuck) => (GoalStage.held, null),
      GoalRow(startAt: _?) => (GoalStage.scheduled, null),
      GoalRow(state: GoalState.ready) => (GoalStage.ready, null),
      GoalRow(:final stuck?) when stuck.isNotEmpty => (GoalStage.waiting, null),
      GoalRow(queued: > 0) => (GoalStage.starting, null),
      _ => (GoalStage.part, null),
    };
    return GoalStanding._(goal, stage, item);
  }

  final GoalRow goal;
  final GoalStage stage;

  /// What waits on the owner because of it.
  final NeedsItem? item;

  static bool isAboutLimit(String words) => words.toLowerCase().contains('usage limit');

  Look look(MacStore mac) {
    final Look look = switch (stage) {
      GoalStage.failed => (words: 'Failed', glyph: Glyph.stop, tone: Tone.failed),
      GoalStage.closed => (words: 'Terminal closed', glyph: Glyph.closed, tone: Tone.failed),
      GoalStage.needs => (words: 'Needs you', glyph: Glyph.question, tone: Tone.needs),
      GoalStage.design => (words: 'Design ready', glyph: Glyph.design, tone: Tone.needs),
      GoalStage.review => (words: 'Review stop', glyph: Glyph.flag, tone: Tone.goal),
      GoalStage.working => (words: 'Working', glyph: Glyph.work, tone: Tone.working),
      GoalStage.held => (words: 'Held', glyph: Glyph.clock, tone: Tone.idle),
      GoalStage.waiting => (words: 'Waiting', glyph: Glyph.hour, tone: Tone.idle),
      GoalStage.starting => (words: 'Starting', glyph: Glyph.work, tone: Tone.working),
      GoalStage.paused => (words: 'Paused', glyph: Glyph.pause, tone: Tone.idle),
      GoalStage.part => (words: 'Partly run', glyph: Glyph.goals, tone: Tone.idle),
      GoalStage.ready => (words: 'Ready', glyph: Glyph.goals, tone: Tone.idle),
      GoalStage.scheduled => (
        words: 'Starts ${mac.startWords(goal.startAt) ?? 'later'}',
        glyph: Glyph.clock,
        tone: Tone.idle,
      ),
      GoalStage.done => (words: 'Done', glyph: Glyph.tick, tone: Tone.done),
    };
    final isAlsoPaused = goal.paused && stage != GoalStage.paused && stage != GoalStage.done;
    return isAlsoPaused ? (words: '${look.words} · Paused', glyph: look.glyph, tone: look.tone) : look;
  }

  String get _working => goal.active == 1 ? '1 task working' : '${goal.active} tasks working';

  /// The one line in a list.
  String? get line => _said(switch (stage) {
    GoalStage.failed || GoalStage.closed || GoalStage.needs || GoalStage.design => item?.title ?? goal.stuck,
    GoalStage.review => item?.text ?? goal.stuck,
    GoalStage.held || GoalStage.waiting => goal.stuck,
    GoalStage.working => switch (goal.now.firstOrNull) {
      final now? => goal.active > 1 ? '${now.title}, and ${goal.active - 1} more' : now.title,
      null => _working,
    },
    GoalStage.starting => '${tasksWords(goal.queued)} in line',
    GoalStage.paused => goal.active > 0 ? '$_working. No new tasks start' : 'No new tasks start',
    GoalStage.part => 'The rest hasn’t been run',
    GoalStage.ready || GoalStage.scheduled => tasksWords(goal.total),
    GoalStage.done => null,
  });

  /// What its own page says about it.
  String? sentence(MacStore mac) => _said(switch (stage) {
    GoalStage.failed || GoalStage.closed || GoalStage.needs => item?.text ?? goal.stuck,
    GoalStage.design => item?.title ?? goal.stuck,
    GoalStage.review => [
      ?_said(item?.text ?? goal.stuck),
      if (goal.active > 0) '$_working.',
    ].join(' '),
    GoalStage.held => 'The usage limit is reached. Its tasks start when it resets.',
    GoalStage.part => switch (mac.startWords(goal.startAt)) {
      final at? => 'The rest starts at $at.',
      null => 'The rest hasn’t been run.',
    },
    GoalStage.paused => '$line.',
    GoalStage.ready || GoalStage.scheduled => goal.tldr,
    GoalStage.working || GoalStage.starting || GoalStage.waiting => line,
    GoalStage.done => null,
  });

  static String? _said(String? words) => words == null || words.isEmpty ? null : words;
}
