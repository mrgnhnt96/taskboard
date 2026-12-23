import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../frame/attached_file.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../frame/times.dart';
import '../../models/shared.dart';
import '../../models/work.dart';
import '../../native/phone.dart';
import '../../needs/doing.dart';
import '../../parts/buttons.dart';
import '../../parts/goal_thread.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../../work/task_desk.dart';
import '../../work/task_standing.dart';
import '../needs/matter_page.dart';
import '../needs/more_rows.dart';
import 'attachments.dart';
import 'desked.dart';
import 'folded_text.dart';
import 'goal_page.dart';
import 'stop_sheet.dart';
import 'time_sheet.dart';
import 'two_columns.dart';
import 'work_rows.dart';

/// One task on one Mac.
class TaskPlace extends Place {
  TaskPlace(this.mac, this.ref);

  @override
  final String mac;
  @override
  final String ref;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _TaskPage(this, key: ValueKey('$mac $ref'));
}

class _TaskPage extends StatefulWidget {
  const _TaskPage(this.place, {super.key});

  final TaskPlace place;

  @override
  State<_TaskPage> createState() => _TaskPageState();
}

class _TaskPageState extends DeskedState<_TaskPage, TaskDesk> {
  @override
  String get mac => widget.place.mac;
  @override
  String get id => 'task';
  @override
  String get title => 'Task';

  @override
  TaskDesk make(MacStore mac) => TaskDesk(mac, frame, widget.place, widget.place.ref);

  @override
  Widget page(BuildContext context, TaskDesk desk) {
    final task = desk.isGone ? null : desk.task, stage = desk.stage;
    final actions = task == null || stage == null ? const <Pill>[] : _actions(desk, task, stage);
    return PageFrame(
      id: id,
      title: task?.title ?? title,
      tone: task == null || stage == null ? Tone.plain : stage.look(task, desk.mac).tone,
      leave: Leave.back,
      macs: [desk.mac],
      trailing: task != null && stage != null && stage.isLive && desk.can(Can.stop)
          ? BarPill(
              'Stop',
              id: 'stop-task',
              picks: false,
              onTap: _isOff(desk) || (task.stop?.asking ?? false)
                  ? null
                  : () => askToStopTask(context, onStop: () => desk.stop().ignore()),
            )
          : null,
      head: desk.isGone
          ? PageHead(
              title: 'This task is gone',
              type: TypeStyle.title,
              state: 'No longer there',
              glyph: Glyph.no,
              about: 'It’s no longer on ${desk.mac.name}.',
            )
          : task == null || stage == null
          ? null
          : _head(desk, task, stage),
      refresh: desk.refresh,
      notice: noticeOf(
        desk,
        canAct: actions.any((pill) => pill.id != 'answer'),
        stop: task?.stop,
        onStop: desk.can(Can.stop) ? (Doing.stop, desk.stop) : null,
      ),
      actions: actions,
      slivers: [
        if (task != null && stage != null)
          SliverToBoxAdapter(child: _Body(desk, task, stage))
        else if (!desk.isGone)
          waitingFor(desk, unreadable: 'This task can’t be read.'),
      ],
    );
  }

  bool _isOff(TaskDesk desk) => desk.isBusy || Reading.of(desk.mac).whyNothingCanBeSent != null;

  PageHead _head(TaskDesk desk, Task task, TaskStage stage) {
    final look = stage.look(task, desk.mac), before = desk.before.length, beside = desk.beside;
    final now = clock.now();
    final since = switch (stage) {
      TaskStage.working => switch (task.startedAt) {
        final at? => lengthWords(at, now: now),
        null => null,
      },
      TaskStage.failed || TaskStage.closed || TaskStage.stopped => agoOf(task.updatedAt).toLowerCase(),
      TaskStage.done => switch (task.finishedAt) {
        final at? => agoOf(at).toLowerCase(),
        null => null,
      },
      _ => null,
    };
    return PageHead(
      title: task.title,
      type: TypeStyle.title,
      state: [look.words, ?since].join(' '),
      glyph: look.glyph,
      tone: look.tone,
      prose: switch (stage) {
        TaskStage.after => before == 1 ? 'Starts after one other task' : 'Starts after $before other tasks',
        // It's said in full further down.
        TaskStage.failed => null,
        TaskStage.planned => task.goal == null ? null : task.waiting ?? 'Its goal hasn’t been run',
        _ => stage.line(task),
      },
      about: [task.ref, task.project, ?frame.nameOf(desk.mac)].join(' · '),
      link: switch (task.goal) {
        final goal? => GoalButton(goal, onTap: () => frame.push(GoalPlace(desk.mac.id, goal.ref))),
        null => null,
      },
      under: beside.length > 1
          ? GoalThread([
              for (final one in beside)
                one.ref == task.ref
                    ? Segment.current
                    : switch (TaskStage.of(one)) {
                        TaskStage.done || TaskStage.skipped => Segment.done,
                        TaskStage.working || TaskStage.starting => Segment.running,
                        _ => Segment.waiting,
                      },
            ], tone: look.tone)
          : null,
    );
  }

  /// The main one is last, under the thumb.
  List<Pill> _actions(TaskDesk desk, Task task, TaskStage stage) {
    final isOff = _isOff(desk);
    Pill face(String words, String id, Future<void> Function() act, {bool isMain = true}) => Pill(
      words,
      id: id,
      look: isMain ? PillLook.main : PillLook.quiet,
      glyph: Glyph.face,
      hint: asksForFace,
      onTap: isOff ? null : () => act().ignore(),
    );
    Pill? open(String words) => switch (desk.needsKey) {
      final key? => Pill(
        words,
        id: 'answer',
        look: PillLook.main,
        onTap: () => frame.push(MatterPlace(desk.mac.id, key)),
      ),
      null => null,
    };
    final without = switch (desk.skippable) {
      final item? => Pill(
        'Go on without it',
        id: 'go-on',
        glyph: item.faceId.contains(Can.continue_) ? Glyph.face : null,
        hint: item.faceId.contains(Can.continue_) ? asksForFace : null,
        onTap: isOff ? null : () => desk.skip().ignore(),
      ),
      null => null,
    };
    final later = desk.can(Can.startAt)
        ? Pill(
            task.startAt == null ? 'Start later' : 'Change time',
            id: 'start-later',
            onTap: isOff
                ? null
                : () => openStartTime(
                    context,
                    desk.mac,
                    isGoal: false,
                    startAt: task.startAt,
                    onSet: (at) => desk.setTime(at).ignore(),
                    onDrop: task.startAt != null && desk.can(Can.unschedule) ? () => desk.dropTime().ignore() : null,
                  ),
          )
        : null;
    final canStart = desk.can(Can.start), canResume = desk.can(Can.resume);
    return [
      ...switch (stage) {
        TaskStage.needs => [?open('Answer')],
        TaskStage.design => [?open('See the design')],
        TaskStage.failed => [
          ?without,
          if (desk.can(Can.tryAgain))
            face('Try again', 'try-again', desk.tryAgain)
          else if (canStart)
            face('Start again', 'start-again', desk.startAgain),
        ],
        TaskStage.closed => [?without, if (canResume) face('Restart', 'restart', desk.restart)],
        TaskStage.stopped => [
          if (canStart) face('Start again', 'start-again', desk.startAgain, isMain: !canResume),
          if (canResume) face('Resume', 'resume', desk.resume),
        ],
        TaskStage.held => [if (canStart) face('Start now anyway', 'start-anyway', () => desk.start(isEarly: true))],
        TaskStage.scheduled || TaskStage.queued || TaskStage.planned => [
          ?later,
          if (canStart) face('Start now', 'start', desk.start),
        ],
        TaskStage.skipped => [if (canStart) face('Start again', 'start-again', desk.startAgain)],
        TaskStage.done || TaskStage.working || TaskStage.starting || TaskStage.after => const [],
      },
    ];
  }
}

class _Body extends StatefulWidget {
  const _Body(this.desk, this.task, this.stage);

  final TaskDesk desk;
  final Task task;
  final TaskStage stage;

  @override
  State<_Body> createState() => _BodyState();
}

class _BodyState extends State<_Body> {
  final _file = AttachedFile();
  var _showsHistory = false;

  @override
  void dispose() {
    _file.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final _Body(:desk, :task, :stage) = widget;
    Widget folded(String text, String field) =>
        FoldedText(text, mac: desk.mac, of: task.ref, field: field, isCut: task.cut.contains(field));
    return TwoColumns(
      first: [
        if (stage == TaskStage.after) _waiting(context, desk),
        if (stage == TaskStage.failed)
          if (task.latest ?? task.result case final why? when why.isNotEmpty)
            PageSection(id: 'why', title: 'What stopped it', child: SunkenText(why)),
        if (stage == TaskStage.done)
          if (task.result case final result? when result.isNotEmpty)
            PageSection(id: 'result', title: 'Result', child: folded(result, 'result')),
        if (task.pr case final pull?) PageSection(id: 'pr', title: 'Pull request', child: _Pull(pull)),
        if (task.detail case final detail? when detail.isNotEmpty)
          PageSection(id: 'detail', title: 'What to do', child: folded(detail, 'detail')),
      ],
      second: [
        if (task.attachments > 0)
          PageSection(
            id: 'attachments',
            title: 'Attachments',
            child: AttachmentRows(desk.attachments, mac: desk.mac, file: _file, hasSides: false),
          ),
        if (desk.history.rows.isNotEmpty) _history(context, desk),
      ],
    );
  }

  Widget _waiting(BuildContext context, TaskDesk desk) {
    final before = desk.before, frame = Frame.of(context);
    return Semantics(
      identifier: 'waiting',
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Padding(
            padding: const EdgeInsets.only(top: Space.related),
            child: GroupHeading('Waiting for'),
          ),
          for (final one in before.take(5))
            TaskLine(one, desk.mac, onTap: () => frame.push(TaskPlace(desk.mac.id, one.ref))),
          if (before.length > 5)
            InSides(
              child: Words('And ${before.length - 5} more', TypeStyle.meta, color: Palette.of(context).faint),
            ),
        ],
      ),
    );
  }

  Widget _history(BuildContext context, TaskDesk desk) {
    final palette = Palette.of(context), history = desk.history, now = clock.now();
    final older = history.total - 3;
    return PageSection(
      id: 'history',
      title: 'History',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final one in _showsHistory ? history.rows : history.rows.take(3))
            MergeSemantics(
              child: Semantics(
                identifier: 'history-${one.id}',
                container: true,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: Space.related),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Said(one.text, TypeStyle.body, color: palette.text),
                      Words('${one.who} · ${timeWords(one.at, now: now)}', TypeStyle.meta, color: palette.faint),
                    ],
                  ),
                ),
              ),
            ),
          if (!_showsHistory && older > 0)
            Align(
              alignment: Alignment.centerLeft,
              child: LinkWords('Show $older older', id: 'show-older', isFlush: true, onTap: () => setState(() => _showsHistory = true)),
            )
          else if (_showsHistory && history.hasMore)
            MoreRows(history.more, key: ValueKey(history.rows.length), child: const SkeletonRows(count: 1)),
        ],
      ),
    );
  }
}

/// What's known of its pull request, and the way to it.
class _Pull extends StatelessWidget {
  const _Pull(this.pull);

  final PullRequest pull;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    final url = pull.url, name = ['#${pull.num}', ?pull.title].join(' ');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final (:words, :glyph, :tone) in pullLooks(pull))
          Padding(
            padding: const EdgeInsets.only(bottom: Space.inside),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: Space.item,
              children: [
                GlyphIcon(glyph, color: palette.shades(tone).color),
                Expanded(child: Words(words, TypeStyle.body, color: palette.text)),
              ],
            ),
          ),
        if (url != null && url.startsWith('https://'))
          Press(
            id: 'pr-link',
            onTap: () => Phone.open(url).ignore(),
            label: name,
            hint: 'Opens in GitHub',
            corner: Corner.tag,
            builder: (_, isPressed) => Opacity(
              opacity: isPressed ? .6 : 1,
              child: ConstrainedBox(
                constraints: const BoxConstraints(minHeight: Measure.hit),
                child: Row(
                  spacing: Space.related,
                  children: [
                    Flexible(child: Words(name, TypeStyle.strong, color: palette.link)),
                    GlyphIcon(Glyph.leaves, size: 20, color: palette.link),
                  ],
                ),
              ),
            ),
          ),
      ],
    );
  }
}
