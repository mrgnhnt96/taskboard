import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../../frame/attached_file.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/shared.dart';
import '../../models/work.dart';
import '../../needs/doing.dart';
import '../../parts/buttons.dart';
import '../../parts/fact_line.dart';
import '../../parts/goal_thread.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../../work/goal_desk.dart';
import '../../work/goal_standing.dart';
import '../../work/group_look.dart';
import '../needs/matter_page.dart';
import 'attachments.dart';
import 'desked.dart';
import 'folded_text.dart';
import 'goal_find_page.dart';
import 'goal_list.dart';
import 'goal_sheets.dart';
import 'stop_sheet.dart';
import 'task_page.dart';
import 'time_sheet.dart';
import 'two_columns.dart';
import 'work_rows.dart';

/// One goal on one Mac.
class GoalPlace extends Place {
  GoalPlace(this.mac, this.ref);

  @override
  final String mac;
  @override
  final String ref;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _GoalPage(this, key: ValueKey('$mac $ref'));
}

enum _Part { tasks, about, attachments }

class _GoalPage extends StatefulWidget {
  const _GoalPage(this.place, {super.key});

  final GoalPlace place;

  @override
  State<_GoalPage> createState() => _GoalPageState();
}

class _GoalPageState extends DeskedState<_GoalPage, GoalDesk> {
  final _file = AttachedFile();
  GoalScroll? _scroll;
  var _part = _Part.tasks;

  @override
  String get mac => widget.place.mac;
  @override
  String get id => 'goal';
  @override
  String get title => 'Goal';

  @override
  GoalDesk make(MacStore mac) {
    final desk = GoalDesk(mac, frame, widget.place, widget.place.ref);
    desk.tasks.onNews = _say;
    _scroll?.dispose();
    _scroll = GoalScroll(desk.tasks);
    return desk;
  }

  @override
  void dispose() {
    _scroll?.dispose();
    _file.dispose();
    super.dispose();
  }

  void _say(String words) {
    if (mounted) SemanticsService.sendAnnouncement(View.of(context), words, Directionality.of(context)).ignore();
  }

  void _filter(GoalDesk desk) => openTaskFilter(context, desk.tasks, onPick: (group) => _show(desk, group)).ignore();

  void _show(GoalDesk desk, TaskGroup? group) {
    if (_part != _Part.tasks) setState(() => _part = _Part.tasks);
    desk.tasks.filter = group;
    _scroll?.goToStart().ignore();
    _say(group == null ? 'All tasks' : '${group.title}, ${desk.tasks.countOf(group)}');
  }

  @override
  Widget page(BuildContext context, GoalDesk desk) => ListenableBuilder(
    listenable: desk.tasks,
    builder: (context, _) {
      final goal = desk.isGone ? null : desk.goal, standing = desk.standing;
      final actions = goal == null || standing == null ? const <Pill>[] : _actions(desk, goal, standing);
      return Listener(
        onPointerDown: (_) => desk.tasks.isHeld = true,
        onPointerUp: (_) => desk.tasks.isHeld = false,
        onPointerCancel: (_) => desk.tasks.isHeld = false,
        child: PageFrame(
          id: id,
          title: goal?.name ?? title,
          tone: goal == null || standing == null ? Tone.plain : standing.look(desk.mac).tone,
          leave: Leave.back,
          macs: [desk.mac],
          scroll: _scroll!.scroll,
          middle: goal == null || _part != _Part.tasks ? null : _middle(context, desk),
          trailing: goal != null && desk.can(Can.stop)
              ? BarPill(
                  'Stop all',
                  id: 'stop-all',
                  picks: false,
                  onTap: _isOff(desk)
                      ? null
                      : () => askToStopGoal(context, standing!, desk.mac, onStop: () => desk.stop().ignore()).ignore(),
                )
              : null,
          head: desk.isGone
              ? PageHead(
                  title: 'This goal is gone',
                  type: TypeStyle.title,
                  state: 'No longer there',
                  glyph: Glyph.no,
                  about: 'It’s no longer on ${desk.mac.name}.',
                )
              : goal == null || standing == null
              ? null
              : _head(desk, goal, standing),
          refresh: desk.refresh,
          notice: noticeOf(
            desk,
            canAct: actions.any((pill) => !_opens.contains(pill.id)),
            stop: goal?.stop,
            onStop: desk.can(Can.stop) ? (Doing.stopAll, desk.stop) : null,
          ),
          actions: actions,
          slivers: [
            if (goal != null) ...[
              SliverToBoxAdapter(child: _tabs(context, desk, goal)),
              ...switch (_part) {
                _Part.tasks => goalTaskSlivers(
                  context,
                  desk.tasks,
                  _scroll!,
                  onFind: () => frame.push(GoalFindPlace(desk.mac.id, goal.ref, goal.name)),
                  onFilter: () => _filter(desk),
                ),
                _Part.about => [SliverToBoxAdapter(child: _About(desk, goal))],
                _Part.attachments => [
                  SliverToBoxAdapter(
                    child: Padding(
                      padding: const EdgeInsets.only(top: Space.related),
                      child: AttachmentRows(desk.attachments, mac: desk.mac, file: _file),
                    ),
                  ),
                ],
              },
            ] else if (!desk.isGone)
              waitingFor(desk, unreadable: 'This goal can’t be read.'),
          ],
        ),
      );
    },
  );

  /// The actions that only open a page, which work without the Mac too.
  static const _opens = {'answer', 'design', 'failed-task'};

  bool _isOff(GoalDesk desk) => desk.isBusy || Reading.of(desk.mac).whyNothingCanBeSent != null;

  /// With large letters the row of the filter scrolls away, so the bar has it.
  Widget? _middle(BuildContext context, GoalDesk desk) {
    final room = Room.of(context), tasks = desk.tasks;
    if (room.isLargeText) return tasks.canFilter ? FilterPill(tasks, isInBar: true, onTap: () => _filter(desk)) : null;
    return tasks.hasJump ? WaveJump(tasks, _scroll!) : null;
  }

  PageHead _head(GoalDesk desk, Goal goal, GoalStanding standing) {
    final look = standing.look(desk.mac), isDone = standing.stage == GoalStage.done;
    final others = desk.tasks.countOf(TaskGroup.needs);
    // A filter hides what waits on the owner, so the head says how much there is and shows it.
    final isHidden = others > 1 && desk.tasks.filter != null && desk.tasks.filter != TaskGroup.needs;
    return PageHead(
      title: goal.name,
      type: TypeStyle.title,
      state: isHidden ? 'Needs you · $others' : look.words,
      glyph: isHidden ? Glyph.question : look.glyph,
      tone: isHidden ? Tone.needs : look.tone,
      onState: isHidden ? () => _show(desk, TaskGroup.needs) : null,
      count: goal.total == 0
          ? null
          : goal.done > 0
          ? '${goal.done} of ${goal.total}'
          : tasksWords(goal.total),
      prose: isDone ? goal.result ?? standing.sentence(desk.mac) : standing.sentence(desk.mac),
      about: [
        goal.ref,
        goal.project,
        ?frame.nameOf(desk.mac),
        if (goal.finishedAt case final at? when isDone) 'Finished ${whenWords(at)}',
      ].join(FactLine.between),
      aboutLink: FactLink(
        goal.project,
        id: 'project-goals',
        label: 'Goals in ${goal.project}',
        onTap: () => frame.showGoalsOf((mac: desk.mac.id, project: goal.project)),
      ),
      under: goal.total > 0 ? GoalThread.of(goal, tone: look.tone) : null,
    );
  }

  /// The main one is last, under the thumb.
  List<Pill> _actions(GoalDesk desk, Goal goal, GoalStanding standing) {
    final isOff = _isOff(desk);
    Pill act(String words, String id, Future<void> Function() act, {bool isMain = false, bool hasFace = false}) => Pill(
      words,
      id: id,
      look: isMain ? PillLook.main : PillLook.quiet,
      glyph: hasFace ? Glyph.face : null,
      hint: hasFace ? asksForFace : null,
      onTap: isOff ? null : () => act().ignore(),
    );
    Pill opening(String words, String id, Place place) =>
        Pill(words, id: id, look: PillLook.main, onTap: () => frame.push(place));

    Pill? resume({bool isMain = false}) =>
        desk.can(Can.unpause) ? act('Resume', 'resume', desk.resume, isMain: isMain, hasFace: true) : null;
    final pause = desk.can(Can.pause) ? act('Pause', 'pause', desk.pause) : null;
    final second = pause ?? resume();
    final item = switch (desk.needsKey) {
      final key? => MatterPlace(desk.mac.id, key),
      null => null,
    };
    final later = desk.can(Can.runAt)
        ? Pill(
            goal.startAt == null ? 'Run later' : 'Change time',
            id: 'run-later',
            onTap: isOff
                ? null
                : () => openStartTime(
                    context,
                    desk.mac,
                    isGoal: true,
                    startAt: goal.startAt,
                    onSet: (at) => desk.setTime(at).ignore(),
                    onDrop: goal.startAt != null && desk.can(Can.unschedule) ? () => desk.dropTime().ignore() : null,
                  ).ignore(),
          )
        : null;

    return switch (standing.stage) {
      GoalStage.needs => [?second, if (item != null) opening('Answer', 'answer', item)],
      GoalStage.design => [?second, if (item != null) opening('See the design', 'design', item)],
      GoalStage.failed => [
        ?second,
        if (desk.failedTask case final ref?) opening('See what failed', 'failed-task', TaskPlace(desk.mac.id, ref)),
      ],
      GoalStage.closed => [
        ?second,
        if (desk.can(Can.restart)) act('Restart', 'restart', desk.restart, isMain: true, hasFace: true),
      ],
      GoalStage.review => [
        ?resume(),
        if (desk.review case final review?)
          act('Continue', 'continue', desk.carryOn, isMain: true, hasFace: review.faceId.contains(Can.continue_)),
      ],
      GoalStage.held => [
        ?second,
        if (desk.can(Can.run))
          act('Run now anyway', 'run-anyway', () => desk.run(isEarly: true), isMain: true, hasFace: true),
      ],
      GoalStage.paused => [?resume(isMain: true)],
      GoalStage.working || GoalStage.starting || GoalStage.waiting => [?second],
      GoalStage.part || GoalStage.ready || GoalStage.scheduled => [
        ?later,
        if (desk.can(Can.run))
          act(goal.done + goal.failed > 0 ? 'Run the rest' : 'Run now', 'run', desk.run, isMain: true, hasFace: true),
      ],
      GoalStage.done => const [],
    };
  }

  Widget _tabs(BuildContext context, GoalDesk desk, Goal goal) {
    final parts = {
      _Part.tasks: 'Tasks',
      _Part.about: 'About',
      if (goal.attachments > 0) _Part.attachments: 'Attachments',
    };
    return InSides(
      // The words start where the page's do.
      more: const EdgeInsets.fromLTRB(-Space.item, Space.item, -Space.item, 0),
      child: Semantics(
        identifier: 'goal-tabs',
        container: true,
        explicitChildNodes: true,
        role: SemanticsRole.tabBar,
        child: Wrap(
          children: [
            for (final MapEntry(key: part, value: words) in parts.entries)
              _Tab(
                words,
                id: 'goal-tab-${part.name}',
                isChosen: part == _part,
                onTap: () {
                  if (part == _part) return;
                  Haptic.choose.play();
                  setState(() => _part = part);
                },
              ),
          ],
        ),
      ),
    );
  }
}

class _Tab extends StatelessWidget {
  const _Tab(this.words, {required this.id, required this.isChosen, required this.onTap});

  final String words;
  final String id;
  final bool isChosen;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: id,
      onTap: onTap,
      isChosen: isChosen,
      role: SemanticsRole.tab,
      corner: Measure.hit / 2,
      builder: (context, isPressed) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.related),
        decoration: BoxDecoration(
          color: isChosen || isPressed ? palette.sunken : null,
          borderRadius: BorderRadius.circular(Measure.hit / 2),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            Flexible(
              child: Words(
                words,
                isChosen ? TypeStyle.bold : TypeStyle.strong,
                color: isChosen ? palette.text : palette.faint,
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _About extends StatelessWidget {
  const _About(this.desk, this.goal);

  final GoalDesk desk;
  final Goal goal;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    final isDone = desk.standing?.stage == GoalStage.done;
    final what = isDone ? null : goal.tldr, outcome = goal.outcome;
    return TwoColumns(
      first: [
        if (what != null && what.isNotEmpty)
          PageSection(
            id: 'about-what',
            title: 'What it’s for',
            child: Said(what, TypeStyle.body, color: palette.prose),
          ),
        if (outcome != null && outcome.isNotEmpty)
          PageSection(
            id: 'about-outcome',
            title: 'Done when',
            child: FoldedText(
              outcome,
              mac: desk.mac,
              of: goal.ref,
              field: 'outcome',
              isCut: goal.cut.contains('outcome'),
            ),
          ),
      ],
      second: [
        PageSection(
          id: 'about-order',
          title: 'How it runs',
          child: MergeSemantics(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Words('Order', TypeStyle.meta, color: palette.faint),
                Words(
                  goal.waves.length > 1 ? 'One wave at a time' : 'All at once, as places free up',
                  TypeStyle.body,
                  color: palette.text,
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}
