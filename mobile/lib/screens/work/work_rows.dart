import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../frame/times.dart';
import '../../models/later.dart';
import '../../models/shared.dart';
import '../../models/work.dart';
import '../../parts/buttons.dart';
import '../../parts/goal_thread.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/goal_standing.dart';
import '../../work/issue_look.dart';
import '../../work/task_standing.dart';

/// `Dec 19`, `3:20 PM`: when something was finished.
String whenWords(DateTime at) {
  final day = at.toLocal();
  return daysTo(day, from: clock.now()) == 0 ? clockWords(day) : dateWords(day);
}

String agoOf(DateTime at) => agoWords(at, now: clock.now());

/// A goal in a list.
class GoalLine extends StatelessWidget {
  const GoalLine(this.standing, this.mac, {super.key, this.where = const [], required this.onTap});

  final GoalStanding standing;
  final MacStore mac;

  /// The project and the Mac, when the list has more than one of them.
  final List<String> where;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final goal = standing.goal, look = standing.look(mac), isDone = standing.stage == GoalStage.done;
    final hasRun = standing.stage.group == GoalGroup.stuck || standing.stage.group == GoalGroup.running;
    return ItemRow(
      id: 'goal-${goal.ref}',
      glyph: look.glyph,
      tone: look.tone,
      title: goal.name,
      about: isDone ? null : About(look.words, tone: look.tone, rest: standing.line),
      where: [if (isDone && goal.finishedAt != null) whenWords(goal.finishedAt!), ...where].join(' · '),
      under: hasRun && goal.total > 0 ? _Progress(goal, look.tone) : null,
      onTap: onTap,
    );
  }
}

class _Progress extends StatelessWidget {
  const _Progress(this.goal, this.tone);

  final GoalRow goal;
  final Tone tone;

  @override
  Widget build(BuildContext context) {
    final count = Words(
      '${goal.done} of ${goal.total}',
      TypeStyle.meta,
      color: Palette.of(context).faint,
      isTabular: true,
    );
    final thread = GoalThread.of(goal, tone: tone);
    return Padding(
      padding: const EdgeInsets.only(top: Space.related),
      child: Room.of(context).isLargeText
          ? Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [SizedBox(width: double.infinity, child: thread), count],
            )
          : Row(
              spacing: Space.item,
              children: [
                Expanded(child: thread),
                count,
              ],
            ),
    );
  }
}

/// A task in a list.
class TaskLine extends StatelessWidget {
  const TaskLine(
    this.task,
    this.mac, {
    super.key,
    this.isAfter = false,
    this.waitsOn = const [],
    this.where,
    required this.onTap,
  });

  final TaskRow task;
  final MacStore mac;

  /// An earlier wave of its goal has work left.
  final bool isAfter;

  /// The tasks it starts after, when they're known.
  final List<TaskRow> waitsOn;

  /// Its wave, or its goal, where that isn't clear from the list.
  final String? where;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final stage = TaskStage.of(task, isAfter: isAfter || waitsOn.isNotEmpty), look = stage.look(task, mac);
    final pull = switch (task.pr) {
      final pull? when stage != TaskStage.done && stage != TaskStage.skipped => pull,
      _ => null,
    };
    final after = switch (waitsOn) {
      [] => null,
      [final one] => 'After ${one.title}',
      [final one, ...final rest] => 'After ${one.title}, and ${rest.length} more',
    };
    return ItemRow(
      id: 'task-${task.ref}',
      glyph: look.glyph,
      tone: look.tone,
      title: task.title,
      about: About(look.words, tone: look.tone, rest: stage == TaskStage.after ? after : stage.line(task)),
      where: [
        if (pull != null) ...['#${pull.num}', ?pullWords(pull)],
        ?where,
      ].join(' · '),
      onTap: onTap,
    );
  }
}

/// A backlog item in a list.
class IssueLine extends StatelessWidget {
  const IssueLine(this.issue, {super.key, this.where = const [], this.actions, this.hint, required this.onTap});

  final IssueRow issue;
  final List<String> where;
  final Map<String, VoidCallback>? actions;
  final String? hint;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) => ItemRow(
    id: 'issue-${issue.ref}',
    glyph: issue.kind.glyph,
    tone: Tone.plain,
    title: issue.title,
    where: [
      issue.kind.title,
      agoOf(issue.createdAt),
      ...where,
    ].join(' · '),
    actions: actions,
    hint: hint,
    onTap: onTap,
  );
}

/// The goal something belongs to, in its head.
class GoalButton extends StatelessWidget {
  const GoalButton(this.goal, {super.key, required this.onTap});

  final GoalLink goal;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: 'goal-link',
      onTap: onTap,
      label: goal.name,
      hint: 'Opens its goal',
      corner: Corner.tag,
      builder: (_, isPressed) => Opacity(
        opacity: isPressed ? .6 : 1,
        child: ConstrainedBox(
          constraints: const BoxConstraints(minHeight: Measure.hit),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: Space.related,
            children: [
              GlyphIcon(Glyph.goals, size: 16, color: palette.text),
              Flexible(child: Words(goal.name, TypeStyle.metaStrong, color: palette.text)),
              GlyphIcon(Glyph.go, size: 16, color: palette.faint),
            ],
          ),
        ),
      ),
    );
  }
}

/// A heading that shows or hides what's under it.
class FoldHeading extends StatelessWidget {
  const FoldHeading(
    this.title, {
    super.key,
    required this.id,
    required this.isOpen,
    required this.onTap,
    this.count,
    this.isDone = false,
    this.hint,
  });

  final String title;
  final String id;
  final bool isOpen;

  /// Null when it doesn't fold.
  final VoidCallback? onTap;
  final String? count;
  final bool isDone;
  final String? hint;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    Widget line(bool isPressed) => Container(
      constraints: const BoxConstraints(minHeight: Measure.button),
      color: isPressed ? palette.sunken : palette.surface,
      padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
      child: Row(
        spacing: Space.item,
        children: [
          // With large text the count goes under the title.
          Expanded(
            child: Wrap(
              alignment: WrapAlignment.spaceBetween,
              crossAxisAlignment: WrapCrossAlignment.center,
              spacing: Space.item,
              children: [
                Words(title, TypeStyle.bold, color: palette.text),
                if (count case final count?)
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    spacing: Space.inside,
                    children: [
                      if (isDone) GlyphIcon(Glyph.tick, size: 16, color: palette.done.color),
                      Flexible(child: Words(count, TypeStyle.meta, color: palette.faint, isTabular: true)),
                    ],
                  ),
              ],
            ),
          ),
          if (onTap != null) Turning(isOpen: isOpen),
        ],
      ),
    );
    return Semantics(
      header: true,
      child: onTap == null
          ? MergeSemantics(child: Semantics(identifier: id, container: true, child: line(false)))
          : Press(
              id: id,
              onTap: onTap,
              label: title,
              value: [?count, if (isDone) 'done', isOpen ? 'open' : 'closed'].join(', '),
              hint: hint,
              builder: (_, isPressed) => line(isPressed),
            ),
    );
  }
}

/// The sign that something folds. It points down once it's open.
class Turning extends StatelessWidget {
  const Turning({super.key, required this.isOpen});

  final bool isOpen;

  @override
  Widget build(BuildContext context) => AnimatedRotation(
    turns: isOpen ? .25 : 0,
    duration: Motion.isStill(context) ? Duration.zero : Motion.press.duration,
    child: GlyphIcon(Glyph.go, size: 16, color: Palette.of(context).faint),
  );
}

/// A link under rows, in line with their words.
class RowsLink extends StatelessWidget {
  const RowsLink(this.words, {super.key, required this.id, required this.onTap, this.indent = 0});

  final String words;
  final String id;
  final VoidCallback? onTap;
  final double indent;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(left: Sides.of(context).left + Measure.icon + Space.item + indent, right: Sides.of(context).right),
    child: Align(alignment: Alignment.centerLeft, child: LinkWords(words, id: id, isFlush: true, onTap: onTap)),
  );
}
