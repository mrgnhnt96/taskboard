import 'package:flutter/widgets.dart';

import '../../frame/attached_file.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/work.dart';
import '../../plan/plan.dart';
import '../../plan/reading.dart';
import '../../parts/buttons.dart';
import '../../parts/goal_thread.dart';
import '../../parts/notice.dart';
import '../../parts/opening_row.dart';
import '../../parts/rising.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../parts/undo_bar.dart';
import '../../store/contents.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../needs/long_text.dart';
import '../needs/watched.dart';
import '../work/attachments.dart';
import '../work/goal_page.dart';
import '../work/task_page.dart';

/// Where a plan is read and run: one Claude is making, or the goal or the task it became.
class PlanPlace extends Place {
  PlanPlace(this.mac, int this.plan, {this.undo}) : ref = null;

  /// By the goal's or the task's own ref.
  PlanPlace.of(this.mac, String this.ref) : plan = null, undo = null;

  @override
  final String mac;
  final int? plan;
  @override
  final String? ref;

  /// Offered while the second plan of some words is made.
  final Undo? undo;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _PlanPage(this);

  bool isSameAs(Place? other) => other is PlanPlace && other.mac == mac && other.plan == plan && other.ref == ref;
}

class _PlanPage extends StatefulWidget {
  const _PlanPage(this.place);

  final PlanPlace place;

  @override
  State<_PlanPage> createState() => _PlanPageState();
}

class _PlanPageState extends State<_PlanPage> {
  late Frame _frame;
  Plan? _plan;
  final _file = AttachedFile();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _frame = Frame.of(context);
    _follow();
  }

  @override
  void didUpdateWidget(_PlanPage before) {
    super.didUpdateWidget(before);
    if (!identical(before.place, widget.place)) _follow(isAnother: true);
  }

  void _follow({bool isAnother = false}) {
    final mac = _frame.macs[widget.place.mac];
    if (mac != null && (isAnother || !identical(mac, _plan?.mac))) {
      _plan?.dispose();
      _plan = Plan(mac, _frame, widget.place);
    }
  }

  @override
  void dispose() {
    _plan?.dispose();
    _file.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => switch (_plan) {
    final plan? => ListenableBuilder(listenable: plan, builder: (context, _) => _page(context, plan)),
    null => const PageFrame(
      id: 'plan',
      title: 'Plan',
      leave: Leave.back,
      slivers: [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
    ),
  };

  Widget _page(BuildContext context, Plan plan) {
    final Plan(:reading, :goal, :task, :mac) = plan;
    final name = goal?.name ?? task?.title;
    final words = switch (plan.words?.trim()) {
      final words? => '“$words”',
      null => '',
    };
    final about = [
      ?(goal?.ref ?? task?.ref),
      ?(goal?.project ?? task?.project ?? plan.plan?.project),
      ?_frame.nameOf(mac),
    ].join(' · ');
    return PageFrame(
      id: 'plan',
      title: plan.isUnread ? 'Plan' : name ?? 'Prompt',
      tone: plan.isUnread ? Tone.plain : reading.tone,
      leave: Leave.back,
      macs: [mac],
      refresh: plan.refresh,
      more: plan.tasks?.hasMore ?? false ? plan.tasks!.more : null,
      trailing: plan.isUnread || !reading.canDrop && !reading.canStartOver && !plan.canPlanOther
          ? null
          : GlyphButton(Glyph.more, id: 'more', label: 'More', onTap: () => _more(plan, reading)),
      head: plan.isGone
          ? PageHead(title: 'This plan was dropped', type: TypeStyle.title, state: 'No longer there', glyph: Glyph.goals, about: mac.name)
          : plan.isUnread
          ? null
          : PageHead(
              title: name ?? words,
              type: name == null ? TypeStyle.said : TypeStyle.title,
              state: reading.state,
              glyph: reading.glyph,
              tone: reading.tone,
              about: about,
              isLive: true,
              under: switch (reading.stage) {
                _ when task == null => GoalThread(
                  switch (goal) {
                    final goal? => GoalThread.segmentsOf(goal),
                    null => [reading.stage == PlanStage.stopped ? Segment.current : Segment.running],
                  },
                  tone: reading.tone,
                ),
                PlanStage.running => GoalThread(const [Segment.running], tone: reading.tone),
                _ => null,
              },
            ),
      notice: _notice(plan, reading),
      actions: _actions(plan, reading),
      slivers: [
        if (plan.isGone)
          const SliverToBoxAdapter(child: SizedBox.shrink())
        else if (plan.isUnread)
          SliverToBoxAdapter(
            child: switch (plan.trouble) {
              // Nothing is read until the Mac is back, and the banner says why.
              _ when mac.isGone => const QuietBlock('Nothing read yet', id: 'unread'),
              final why? => QuietBlock(why, id: 'trouble'),
              null => const SkeletonRows(count: 3),
            },
          )
        else if (task != null)
          SliverList.list(
            children: [
              for (final (id, title, words) in [
                ('detail', 'Details', plan.detail),
                ('done-when', 'Done when', plan.doneWhen),
                ('estimate', 'Estimate', _estimate(task.estMin)),
              ])
                if (words.trim().isNotEmpty) PageSection(id: id, title: title, child: Prose(words.trim())),
              _Sent(plan, _file),
            ],
          )
        else if (goal == null) ...[
          SliverToBoxAdapter(child: _Making(plan, reading)),
          SliverToBoxAdapter(child: _Sent(plan, _file, hasWords: false)),
        ] else
          ..._whole(context, plan, goal, reading),
      ],
    );
  }

  List<Widget> _whole(BuildContext context, Plan plan, Goal goal, PlanReading reading) {
    final room = Room.of(context), loose = plan.looseTasks;
    final waves = [for (final wave in goal.waves) _Wave(plan, wave, key: ValueKey(wave.wave))];
    final outcome = goal.outcome?.trim() ?? '';
    return [
      SliverList.list(
        children: [
          if (reading.stage == PlanStage.blocked)
            PageSection(id: 'problems', title: 'What’s in the way', child: _Problems(goal.planCheck!.problems))
          else if (reading.dropped case final why?)
            PageSection(id: 'why-not-running', title: 'Why it isn’t running', child: Prose(why)),
          if (outcome.isNotEmpty) PageSection(id: 'outcome', title: 'Done when', child: Prose(outcome)),
        ],
      ),
      if (room.isShort && !room.isLargeText && waves.length > 1)
        SliverToBoxAdapter(
          child: Builder(
            builder: (context) => Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                for (final side in const [0, 1])
                  Sides.column(
                    context,
                    isFirst: side == 0,
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        for (final (place, wave) in waves.indexed)
                          if (place % 2 == side) wave,
                      ],
                    ),
                  ),
              ],
            ),
          ),
        )
      else
        SliverList.list(children: waves),
      if (loose.isNotEmpty)
        SliverToBoxAdapter(
          child: PageSection(
            id: 'tasks',
            title: 'Tasks',
            child: _Tasks(loose, mac: plan.mac, id: 'tasks'),
          ),
        ),
      if (plan.tasks case final tasks? when !tasks.isLoaded || tasks.hasMore)
        const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
      SliverToBoxAdapter(child: _Sent(plan, _file)),
    ];
  }

  static String _estimate(int? minutes) {
    if (minutes == null || minutes <= 0) return '';
    if (minutes == 1) return 'About 1 minute';
    if (minutes < 60) return 'About $minutes minutes';
    // To the half hour, as nobody knows it better than that.
    final halves = (minutes / 30).round();
    return 'About ${halves ~/ 2}${halves.isOdd ? '½' : ''} ${halves == 2 ? 'hour' : 'hours'}';
  }

  Widget? _notice(Plan plan, PlanReading reading) {
    final hasButtons = !plan.isUnread && (reading.buttons.isNotEmpty || plan.hint != null);
    if (hasButtons || plan.deed.failure != null) {
      if (Reading.of(plan.mac).whyNothingCanBeSent case final why?) {
        return Notice(why, id: 'cannot-send', tone: Tone.idle);
      }
    }
    if (plan.deed.failure case final failure?) {
      return Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (failure.canTryAgain)
            LinkWords(failure.act.again, id: 'again', onTap: plan.isBusy ? null : plan.again),
        ],
      );
    }
    if (plan.isUnread) return null;
    if (plan.hint case final hint?) {
      return Notice(
        hint,
        id: 'limit',
        tone: Tone.idle,
        glyph: Glyph.gauge,
        actions: [
          LinkWords(
            'Run it anyway',
            id: 'run-past-limit',
            onTap: plan.isBusy ? null : () => plan.act(const RunPlan(now: true, pastLimit: true)),
          ),
        ],
      );
    }
    return switch (reading.limit) {
      final limit? => Notice(limit.words, id: 'limit', tone: Tone.idle, glyph: Glyph.gauge),
      null => null,
    };
  }

  List<Pill> _actions(Plan plan, PlanReading reading) {
    if (plan.isUnread) return const [];
    final Plan(:goal, :task) = plan;
    final isOff = plan.mac.isGone || plan.isBusy;
    return [
      if (const [PlanStage.running, PlanStage.past].contains(reading.stage)) ...[
        if (goal != null)
          Pill('Open the goal', id: 'open-goal', onTap: () => _frame.push(GoalPlace(plan.mac.id, goal.ref))),
        if (task != null)
          Pill('Open the task', id: 'open-task', onTap: () => _frame.push(TaskPlace(plan.mac.id, task.ref))),
      ],
      for (final PlanButton(:words, :id, :act, :isMain, :needsFace) in reading.buttons)
        Pill(
          words,
          id: id,
          look: isMain ? PillLook.main : PillLook.quiet,
          glyph: needsFace ? Glyph.face : null,
          onTap: switch (act) {
            ChangeWords() => plan.canEdit,
            EditTask() => plan.canEdit && !isOff,
            _ => !isOff,
          }
              ? () => plan.act(act)
              : null,
        ),
    ];
  }

  /// Turning the plan down, or planning it another way.
  void _more(Plan plan, PlanReading reading) => openSheet<void>(
    context,
    (context) => ListenableBuilder(
      listenable: plan,
      builder: (context, _) {
        VoidCallback? then(PlanAct act) => plan.mac.isGone || plan.isBusy
            ? null
            : () {
                Navigator.of(context).pop();
                plan.act(act).ignore();
              };
        final isTask = plan.kind == PlanKind.task, isPrompt = plan.plan != null;
        return SheetFrame(
          plan.goal?.name ?? plan.task?.title ?? 'Plan',
          id: 'plan-more',
          children: [
            if (plan.canPlanOther)
              Choice(
                switch (plan.other) {
                  null => 'Plan it as ${isTask ? 'a goal' : 'one task'}',
                  _ => 'Go back to the ${isTask ? 'goal' : 'one-task'} plan',
                },
                id: 'plan-other',
                glyph: isTask ? Glyph.goals : Glyph.task,
                onTap: then(const PlanOther()),
              ),
            if (reading.canStartOver)
              Choice(
                isPrompt ? 'Change the prompt and plan again' : 'Change the words and plan again',
                id: 'plan-over',
                glyph: Glyph.again,
                onTap: plan.canEdit ? then(const DropPlanned(startsOver: true)) : null,
              ),
            if (reading.canDrop)
              Choice(
                isTask ? 'Drop the task' : 'Drop the goal',
                id: isTask ? 'drop-task' : 'drop-goal',
                glyph: Glyph.bin,
                isGrave: true,
                onTap: then(const DropPlanned()),
              ),
          ],
        );
      },
    ),
  ).ignore();
}

/// What the owner wrote, and what they sent with it.
class _Sent extends StatelessWidget {
  const _Sent(this.plan, this.file, {this.hasWords = true});

  final Plan plan;
  final AttachedFile file;

  /// Off where the page's head says them.
  final bool hasWords;

  @override
  Widget build(BuildContext context) {
    final words = hasWords ? plan.words?.trim() ?? '' : '', attached = plan.attachments;
    if (words.isEmpty && attached == null) return const SizedBox.shrink();
    return PageSection(
      id: 'your-words',
      title: words.isEmpty ? null : 'Your words',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.related,
        children: [
          if (words.isNotEmpty) Prose(words),
          if (attached != null) AttachmentRows(attached, mac: plan.mac, file: file, hasSides: false),
        ],
      ),
    );
  }
}

/// What Claude has done so far, or why it stopped.
class _Making extends StatelessWidget {
  const _Making(this.plan, this.reading);

  final Plan plan;
  final PlanReading reading;

  @override
  Widget build(BuildContext context) {
    if (reading.stage == PlanStage.stopped) {
      return switch (plan.plan?.error) {
        final error? => PageSection(id: 'why-stopped', title: 'Why it stopped', child: Prose(error)),
        null => const SizedBox.shrink(),
      };
    }
    final steps = plan.steps;
    return PageSection(
      id: 'steps',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (place, step) in steps.indexed)
            Rising(
              key: ValueKey(place),
              child: Semantics(
                identifier: 'step-${place + 1}',
                value: place == steps.length - 1 ? 'Now' : 'Done',
                liveRegion: place == steps.length - 1,
                container: true,
                child: Padding(
                  padding: const EdgeInsets.symmetric(vertical: Space.related),
                  child: Row(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: Space.item,
                    children: [
                      SizedBox(
                        height: TypeStyle.body.lineHeight(context),
                        child: Center(child: TaskPip(place == steps.length - 1 ? Tone.working : Tone.done)),
                      ),
                      Expanded(child: Prose(step)),
                    ],
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _Problems extends StatelessWidget {
  const _Problems(this.problems);

  final List<String> problems;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: Space.item,
    children: [
      for (final problem in problems)
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.item,
          children: [
            GlyphIcon(Glyph.stop, color: Palette.of(context).shades(Tone.failed).color, line: TypeStyle.body),
            Expanded(child: Prose(problem)),
          ],
        ),
    ],
  );
}

/// One step of the goal: its tasks, and whether the goal stops after it.
class _Wave extends StatelessWidget {
  const _Wave(this.plan, this.wave, {super.key});

  final Plan plan;
  final Wave wave;

  @override
  Widget build(BuildContext context) {
    final goal = Palette.of(context).shades(Tone.goal).color, id = 'wave-${wave.wave}';
    return PageSection(
      id: id,
      title: '${wave.wave}. ${wave.name ?? ''}'.trim(),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          _Tasks(plan.tasksIn(wave.wave), mac: plan.mac, id: id),
          if (wave.stopAfter)
            Padding(
              padding: const EdgeInsets.only(top: Space.item),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: Space.item,
                children: [
                  GlyphIcon(Glyph.flag, color: goal, line: TypeStyle.strong),
                  Expanded(child: Words('Stops here for your review', TypeStyle.strong, color: goal)),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _Tasks extends StatefulWidget {
  const _Tasks(this.tasks, {required this.mac, required this.id});

  final List<TaskRow> tasks;
  final MacStore mac;
  final String id;

  @override
  State<_Tasks> createState() => _TasksState();
}

class _TasksState extends State<_Tasks> {
  var _isWhole = false;

  @override
  Widget build(BuildContext context) {
    final _Tasks(:tasks, :mac, :id) = widget;
    final isLong = tasks.length > 5 && !_isWhole;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final task in isLong ? tasks.take(3) : tasks)
          OpeningRow(
            task.title,
            key: ValueKey(task.ref),
            id: 'task-${task.ref}',
            lead: TaskPip(_toneOf(task)),
            value: switch (_toneOf(task)) {
              Tone.done => 'Done',
              Tone.failed => 'Failed',
              Tone.needs => 'Needs you',
              Tone.working => 'Running',
              _ => null,
            },
            more: (_) => _TaskWords(mac, task.ref),
          ),
        if (isLong)
          Transform.translate(
            offset: const Offset(-Space.related, 0),
            child: LinkWords('Show all ${tasks.length}', id: '$id-all', onTap: () => setState(() => _isWhole = true)),
          ),
      ],
    );
  }

  static Tone _toneOf(TaskRow task) => switch (task) {
    TaskRow(failed: true) || TaskRow(lost: true) => Tone.failed,
    TaskRow(status: TaskStatus.done) => Tone.done,
    TaskRow(status: TaskStatus.working) || TaskRow(starting: true) => Tone.working,
    TaskRow(status: TaskStatus.needs) => Tone.needs,
    _ => Tone.plain,
  };
}

/// What a task is about, read when its row is opened.
class _TaskWords extends StatelessWidget {
  const _TaskWords(this.mac, this.ref);

  final MacStore mac;
  final String ref;

  @override
  Widget build(BuildContext context) => Watched<Task>(
    mac,
    ref,
    read: (mac, ref) => mac.task(ref),
    builder: (context, task) => Said(
      task == null
          ? mac.isGone
                ? 'Can’t be read right now.'
                : '…'
          : switch (task.detail?.trim() ?? '') {
              '' => 'Nothing more was written.',
              final detail => detail,
            },
      TypeStyle.meta,
      color: Palette.of(context).faint,
    ),
  );
}

/// How far a task is, as a piece of its goal's line. Outlined until it starts.
class TaskPip extends StatelessWidget {
  const TaskPip(this.tone, {super.key});

  final Tone tone;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return SizedBox(
      width: 20,
      height: 6,
      child: DecoratedBox(
        decoration: tone == Tone.plain
            ? BoxDecoration(border: Border.all(color: palette.outline, width: 1.5))
            : BoxDecoration(color: palette.shades(tone).color),
      ),
    );
  }
}
