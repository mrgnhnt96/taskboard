import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../models/work.dart';
import '../parts/goal_thread.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'releases_page.dart';
import 'thing_page.dart';

/// How far a goal is, in a word.
({String state, Glyph glyph, Tone tone}) lookOf(GoalRow goal) => switch (goal) {
  GoalRow(state: GoalState.finished) => (state: 'Done', glyph: Glyph.tick, tone: Tone.done),
  GoalRow(state: GoalState.ready) => (state: 'Ready', glyph: Glyph.goals, tone: Tone.idle),
  GoalRow(paused: true) => (state: 'Paused', glyph: Glyph.pause, tone: Tone.idle),
  GoalRow(:final failed) when failed > 0 => (state: 'Stopped', glyph: Glyph.stop, tone: Tone.failed),
  GoalRow(:final needs) when needs > 0 => (state: 'Needs you', glyph: Glyph.needs, tone: Tone.needs),
  _ => (state: 'Running', glyph: Glyph.work, tone: Tone.working),
};

class GoalsTab extends StatelessWidget {
  const GoalsTab({super.key});

  static bool comesFirst(GoalRow one, GoalRow other) => one.updatedAt.isAfter(other.updatedAt);

  @override
  Widget build(BuildContext context) => Following<GoalRow>(
    make: (mac) => mac.goals(GoalState.running),
    comesFirst: comesFirst,
    builder: (context, running) => Following<GoalRow>(
      make: (mac) => mac.goals(GoalState.ready),
      comesFirst: comesFirst,
      builder: (context, ready) => Following<GoalRow>(
        make: (mac) => mac.goals(GoalState.finished),
        comesFirst: comesFirst,
        builder: (context, finished) => _page(context, {'Running': running, 'Ready': ready, 'Finished': finished}),
      ),
    ),
  );

  Widget _page(BuildContext context, Map<String, Together<GoalRow>> groups) {
    final frame = Frame.of(context), all = groups.values;
    // A later group reads on only once the ones above it are all there.
    final next = all.where((list) => list.hasMore).firstOrNull;
    return PageFrame(
      id: 'goals',
      title: FrameTab.goals.title,
      isMain: true,
      hasTabs: true,
      trailing: const MacsButton(),
      macs: frame.shown,
      head: Builder(
        builder: (context) => Padding(
          padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.related),
          child: const Align(alignment: Alignment.centerRight, child: ReleasesLink()),
        ),
      ),
      refresh: () => Future.wait([for (final list in all) list.refresh()]),
      more: next?.more,
      top: frame.topsOf(FrameTab.goals),
      slivers: [
        if (all.every((list) => list.rows.isEmpty))
          ...rowsOf(
            all.firstWhere((list) => list.isLoading || list.isUnknown || list.unreadable.isNotEmpty, orElse: () => all.first),
            row: (_) => const SizedBox.shrink(),
            empty: const QuietBlock('No goals yet', text: 'Goals group tasks that run in order.'),
          )
        else
          for (final MapEntry(key: title, value: list) in groups.entries)
            if (list.rows.isNotEmpty || list.unreadable.isNotEmpty) ...[
              SliverToBoxAdapter(child: GroupHeading(title, count: list.total)),
              ...rowsOf(list, row: (one) => GoalLine(one), empty: const SizedBox.shrink()),
            ],
      ],
    );
  }
}

/// A goal in a list.
class GoalLine extends StatelessWidget {
  const GoalLine(this.one, {super.key});

  final Placed<GoalRow> one;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), goal = one.item, look = lookOf(goal);
    return ItemRow(
      id: 'goal-${goal.ref}',
      glyph: look.glyph,
      tone: look.tone,
      title: goal.name,
      about: goal.state == GoalState.finished ? null : About(look.state, tone: look.tone, rest: goal.now.firstOrNull?.title),
      where: [goal.project, ?frame.nameOf(one.mac)].join(' · '),
      under: goal.state != GoalState.running || goal.total == 0
          ? null
          : Padding(
              padding: const EdgeInsets.only(top: Space.related),
              child: _Progress(goal, tone: look.tone),
            ),
      onTap: () => frame.push(
        ThingPlace(
          one.mac,
          tab: FrameTab.goals,
          id: 'goal',
          title: goal.name,
          state: look.state,
          glyph: look.glyph,
          tone: look.tone,
          ref: goal.ref,
          project: goal.project,
        ),
      ),
    );
  }
}

/// The goal's tasks as a line, and how many are done. Large words go under the line.
class _Progress extends StatelessWidget {
  const _Progress(this.goal, {required this.tone});

  final GoalRow goal;
  final Tone tone;

  @override
  Widget build(BuildContext context) {
    final thread = GoalThread.of(goal, tone: tone);
    final words = Words(
      '${goal.done} of ${goal.total}',
      TypeStyle.meta,
      color: Palette.of(context).faint,
      isTabular: true,
    );
    return Room.of(context).isLargeText
        ? Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: Space.inside, children: [thread, words])
        : Row(spacing: Space.item, children: [Expanded(child: thread), words]);
  }
}
