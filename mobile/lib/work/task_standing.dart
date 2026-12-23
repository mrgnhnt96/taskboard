import '../models/work.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';
import 'goal_standing.dart';
import 'look.dart';
import 'start_time.dart';

enum TaskStage {
  done,
  skipped,
  closed,
  failed,
  needs,
  design,
  working,
  starting,
  stopped,
  held,
  scheduled,

  /// An earlier wave of its goal has work left.
  after,
  queued,
  planned;

  /// An agent is on it, or waits for an answer.
  bool get isLive => this == working || this == starting || this == needs || this == design;

  factory TaskStage.of(TaskRow task, {bool isAfter = false}) => switch (task) {
    // It failed, and its goal went on without it.
    TaskRow(status: TaskStatus.done, failed: true, group: TaskGroup.done) => skipped,
    TaskRow(status: TaskStatus.done, failed: true) => failed,
    TaskRow(status: TaskStatus.done) => done,
    TaskRow(lost: true) => closed,
    TaskRow(failed: true) => failed,
    // It asked, and was answered.
    TaskRow(status: TaskStatus.needs, group: TaskGroup.working) => working,
    TaskRow(status: TaskStatus.needs) => task.kind == TaskKind.design ? design : needs,
    TaskRow(status: TaskStatus.working) => working,
    TaskRow(status: TaskStatus.queued, starting: true) => starting,
    TaskRow(stopped: true) => stopped,
    TaskRow(:final waiting?) when GoalStanding.isAboutLimit(waiting) => held,
    TaskRow(startAt: _?) => scheduled,
    _ when isAfter => after,
    TaskRow(status: TaskStatus.queued) => queued,
    _ => planned,
  };

  Look look(TaskRow task, MacStore mac) => switch (this) {
    done => (words: 'Done', glyph: Glyph.tick, tone: Tone.done),
    skipped => (words: 'Skipped', glyph: Glyph.no, tone: Tone.idle),
    closed => (words: 'Terminal closed', glyph: Glyph.closed, tone: Tone.failed),
    failed => (words: 'Failed', glyph: Glyph.stop, tone: Tone.failed),
    needs => (words: 'Needs you', glyph: Glyph.question, tone: Tone.needs),
    design => (words: 'Design ready', glyph: Glyph.design, tone: Tone.needs),
    working => (words: 'Working', glyph: Glyph.work, tone: Tone.working),
    starting => (words: 'Starting', glyph: Glyph.work, tone: Tone.working),
    stopped => (words: 'Stopped', glyph: Glyph.pause, tone: Tone.idle),
    held => (words: 'Held', glyph: Glyph.clock, tone: Tone.idle),
    scheduled => (words: 'Starts ${mac.startWords(task.startAt) ?? 'later'}', glyph: Glyph.clock, tone: Tone.idle),
    queued => (words: 'Queued', glyph: Glyph.hour, tone: Tone.idle),
    after || planned => (words: 'Planned', glyph: Glyph.ring, tone: Tone.idle),
  };

  /// What's said after its state.
  String? line(TaskRow task) {
    final words = switch (this) {
      done || skipped || scheduled || planned || after => null,
      held => 'The usage limit is reached. It starts when the limit resets.',
      stopped => 'Its agent stopped partway.',
      queued => task.waiting ?? 'Next when an agent is free',
      _ => task.latest,
    };
    // A to-do says itself in its title.
    return words == null || words.isEmpty || words == task.title ? null : words;
  }
}

/// A task's pull request in a row, in as few words as it takes.
String? pullWords(PullRequest pull) => switch (pull) {
  PullRequest(checks: 'fail') => 'Checks failing',
  PullRequest(review: 'changes') => 'Changes asked for',
  PullRequest(checks: 'pending') => 'Checks running',
  PullRequest(review: 'approved') => 'Approved',
  PullRequest(review: 'pending') => 'Waiting for review',
  _ => null,
};

/// All that's known of a pull request, a fact a line.
List<Look> pullLooks(PullRequest pull) {
  // What it took to get there no longer matters.
  if (pull.label case final label? when label.startsWith('Merged')) {
    return [(words: label, glyph: Glyph.tick, tone: Tone.done)];
  }
  final all = <Look>[
    ...switch (pull.checks) {
      'pass' => [(words: 'Checks passed', glyph: Glyph.tick, tone: Tone.done)],
      'pending' => [(words: 'Checks running', glyph: Glyph.work, tone: Tone.working)],
      'fail' when pull.failing.isEmpty => [(words: 'Checks failed', glyph: Glyph.stop, tone: Tone.failed)],
      'fail' => [for (final name in pull.failing) (words: 'Check failed: $name', glyph: Glyph.stop, tone: Tone.failed)],
      // The Mac watches for checks that haven't been posted yet.
      _ when pull.label == 'Watching checks' => [(words: 'Checks running', glyph: Glyph.work, tone: Tone.working)],
      _ => const [],
    },
    ...switch (pull.review) {
      'approved' => [(words: 'Approved', glyph: Glyph.tick, tone: Tone.done)],
      'changes' => [(words: 'Changes asked for', glyph: Glyph.again, tone: Tone.needs)],
      'pending' => [(words: 'Waiting for review', glyph: Glyph.hour, tone: Tone.idle)],
      _ => const [],
    },
  ];
  return all.isNotEmpty ? all : [if (pull.label case final label?) _stage(label)];
}

/// Where the Mac says a pull request is, before it knows of any check or review.
Look _stage(String label) => switch (label) {
  'Fixing checks' ||
  'Rebasing' ||
  'Addressing comments' => (words: label, glyph: Glyph.work, tone: Tone.working),
  'Checks failed' => (words: label, glyph: Glyph.stop, tone: Tone.failed),
  'Needs you to fix checks' || 'Stuck: no reviewers' => (words: label, glyph: Glyph.warn, tone: Tone.needs),
  'Asking for reviews' ||
  'Awaiting review' ||
  'Awaiting re-review' => (words: 'Waiting for review', glyph: Glyph.hour, tone: Tone.idle),
  'Ready to merge' => (words: label, glyph: Glyph.tick, tone: Tone.done),
  'Closed' => (words: label, glyph: Glyph.no, tone: Tone.idle),
  _ => (words: label, glyph: Glyph.hour, tone: Tone.idle),
};
