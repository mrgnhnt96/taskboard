import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../parts/beside.dart';
import '../../parts/buttons.dart';
import '../../parts/measured.dart';
import '../../parts/notice.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/goal_standing.dart';
import '../../work/goal_tasks.dart';
import '../../work/group_look.dart';
import '../needs/more_rows.dart';
import 'goal_sheets.dart';
import 'live_row.dart';
import 'task_page.dart';
import 'work_rows.dart';

/// Knows where a goal's waves are on its page, and goes to one.
class GoalScroll {
  GoalScroll(this.tasks) {
    scroll.addListener(look);
  }

  final GoalTasks tasks;
  final scroll = ScrollController();

  /// The wave at the top of the screen.
  final at = ValueNotifier<int?>(null);

  final _blocks = <String, GlobalKey>{};
  final _row = GlobalKey();

  /// How high the row with the field and the filter stays under the bar.
  var rowHeight = 0.0;
  var _bar = 0.0;

  /// The space the bar takes, where nothing of the list can be seen.
  double get lid => _bar + rowHeight;

  GlobalKey keyOf(GoalBlock block) => _blocks[block.id] ??= GlobalKey(debugLabel: block.id);

  void dispose() {
    scroll.dispose();
    at.dispose();
  }

  double? _topOf(GlobalKey? key) => switch (key?.currentContext?.findRenderObject()) {
    final RenderSliver sliver when sliver.attached && sliver.geometry != null =>
      sliver.constraints.precedingScrollExtent,
    _ => null,
  };

  void look() {
    if (!scroll.hasClients) return;
    int? last;
    final edge = scroll.offset + lid + 12;
    for (final block in tasks.blocks) {
      if (block is! WaveBlock || block.wave == null) continue;
      last ??= block.wave;
      final top = _topOf(_blocks[block.id]);
      if (top == null || top > edge) break;
      last = block.wave;
    }
    at.value = last;
  }

  /// Under the bar, or as close as the page's end lets it.
  double _reach(double to) => to.clamp(0, scroll.position.maxScrollExtent).toDouble();

  Future<void> goToWave(BuildContext context, int wave) async {
    final id = tasks.reveal(wave), isStill = Motion.isStill(context);
    await WidgetsBinding.instance.endOfFrame;
    // How long the rows before it are is a guess until they were on the screen, so it's looked at again on the way.
    for (var again = 0; again < 6; again++) {
      final top = _topOf(_blocks[id]);
      if (top == null || !scroll.hasClients) return;
      final to = _reach(top - lid);
      if ((to - scroll.offset).abs() < 1) break;
      if (isStill || again > 0) {
        scroll.jumpTo(to);
        await WidgetsBinding.instance.endOfFrame;
      } else {
        await scroll.animateTo(to, duration: Motion.move.duration, curve: Motion.move.curve);
      }
    }
    look();
  }

  /// To where the list starts, once it's scrolled past that.
  Future<void> goToStart() async {
    await WidgetsBinding.instance.endOfFrame;
    final top = _topOf(_row);
    if (top == null || !scroll.hasClients) return;
    final to = _reach(top - _bar);
    if (scroll.offset > to) scroll.jumpTo(to);
    look();
  }
}

/// A goal's tasks, in their waves, as slivers for its page.
List<Widget> goalTaskSlivers(
  BuildContext context,
  GoalTasks tasks,
  GoalScroll scroll, {
  required VoidCallback onFind,
  required VoidCallback onFilter,
}) {
  final room = Room.of(context), isPlain = room.isLargeText;
  scroll._bar = PageFrame.lidOf(context);
  if (!tasks.canFind || isPlain) scroll.rowHeight = 0;
  final goal = tasks.goal, blocks = tasks.blocks, filter = tasks.filter;
  final problems = goal != null && GoalStanding(goal).stage.group == GoalGroup.ready
      ? goal.planCheck?.problems ?? const <String>[]
      : const <String>[];
  final tools = _Tools(tasks, scroll, onFind: onFind, onFilter: onFilter);
  return [
    if (tasks.canFind)
      // It stays under the bar. With large letters it would take too much of the screen, and the bar has the filter.
      isPlain
          ? SliverToBoxAdapter(key: scroll._row, child: tools)
          : PinnedHeaderSliver(
              key: scroll._row,
              child: Measured(
                onHeight: (height) {
                  scroll.rowHeight = height;
                  scroll.look();
                },
                child: ColoredBox(
                  color: Palette.of(context).surface,
                  child: Padding(
                    padding: EdgeInsets.only(top: room.isShort ? room.edges.top : 0),
                    child: tools,
                  ),
                ),
              ),
            ),
    if (problems.isNotEmpty)
      SliverToBoxAdapter(
        child: Semantics(
          identifier: 'plan-check',
          container: true,
          explicitChildNodes: true,
          child: Padding(
            padding: Sides.of(context) + const EdgeInsets.only(top: Space.item),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: Space.related,
              children: [
                for (final (place, problem) in problems.indexed)
                  Notice(problem, id: 'problem-$place', tone: Tone.needs, glyph: Glyph.warn),
              ],
            ),
          ),
        ),
      ),
    if (goal != null && filter != null && tasks.countOf(filter) == 0 && blocks.isEmpty)
      SliverToBoxAdapter(child: QuietBlock(filter.none))
    else if (goal != null && goal.total == 0)
      const SliverToBoxAdapter(child: QuietBlock('No tasks planned yet'))
    else if (tasks.isUnreadable)
      SliverToBoxAdapter(
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            const QuietBlock('Its tasks can’t be read', id: 'tasks-trouble'),
            Padding(
              padding: Sides.of(context),
              child: LinkWords('Try again', id: 'read-tasks-again', onTap: () => tasks.refresh().ignore()),
            ),
          ],
        ),
      )
    else
      for (final block in blocks) _Block(tasks, scroll, block, key: scroll.keyOf(block)),
    if (goal != null && filter != null)
      SliverToBoxAdapter(
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: Space.item),
          child: RowsLink(
            'Show all ${tasksWords(goal.total)}',
            id: 'show-all',
            indent: goal.waves.length > 1 ? Space.item : 0,
            onTap: () => tasks.filter = null,
          ),
        ),
      ),
  ];
}

/// Finds a task, and picks which ones show.
class _Tools extends StatelessWidget {
  const _Tools(this.tasks, this.scroll, {required this.onFind, required this.onFilter});

  final GoalTasks tasks;
  final GoalScroll scroll;
  final VoidCallback onFind;
  final VoidCallback onFilter;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
    final field = Press(
      id: 'find',
      label: 'Find a task',
      onTap: onFind,
      corner: Corner.control,
      builder: (_, isPressed) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.related),
        decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(Corner.control)),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(Glyph.search, color: palette.faint),
            Expanded(child: Words('Find a task', TypeStyle.body, color: palette.faint, maxLines: 1)),
          ],
        ),
      ),
    );
    final hasJump = room.isShort ? tasks.hasSidewaysJump : room.isLargeText && tasks.hasJump;
    final others = [
      if (tasks.canFilter) FilterPill(tasks, onTap: onFilter),
      if (hasJump) WaveJump(tasks, scroll, isInRow: true),
    ];
    return Padding(
      padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
      child: others.isEmpty
          ? field
          : _FieldAnd(field: field, isUnder: room.isLargeText && !room.isShort, others: others),
    );
  }
}

/// The field takes what the buttons leave. When that's too little they go under it.
class _FieldAnd extends StatelessWidget {
  const _FieldAnd({required this.field, required this.isUnder, required this.others});

  static const _least = 148.0;

  final Widget field;
  final bool isUnder;
  final List<Widget> others;

  @override
  Widget build(BuildContext context) {
    final buttons = Wrap(spacing: Space.related, runSpacing: Space.related, children: others);
    if (isUnder) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.related,
        children: [field, buttons],
      );
    }
    return Beside(least: _least, first: field, second: buttons);
  }
}

/// Which tasks show: all of them, or one group with its count.
class FilterPill extends StatelessWidget {
  const FilterPill(this.tasks, {super.key, required this.onTap, this.isInBar = false});

  final GoalTasks tasks;
  final VoidCallback onTap;
  final bool isInBar;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), filter = tasks.filter;
    final shades = palette.shades(filter?.tone ?? Tone.plain), total = tasksWords(tasks.goal?.total ?? 0);
    final color = filter == null ? palette.text : shades.onTint;
    final style = filter == null ? TypeStyle.metaStrong : TypeStyle.metaBold;
    return Press(
      id: isInBar ? 'bar-filter' : 'filter',
      onTap: onTap,
      label: switch (filter) {
        final filter? => 'Show: ${filter.title}, ${tasks.countOf(filter)} of $total',
        null => 'Show: All tasks',
      },
      scale: .97,
      corner: Measure.hit / 2,
      builder: (_, _) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
        decoration: BoxDecoration(
          color: isInBar
              ? palette.raised.withValues(alpha: .72)
              : filter == null
              ? palette.sunken
              : shades.tint,
          borderRadius: BorderRadius.circular(Measure.hit / 2),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: Space.related,
          children: [
            Flexible(child: Words(filter?.title ?? 'All tasks', style, color: color, maxLines: 1)),
            if (filter != null) Words('${tasks.countOf(filter)}', style, color: color, isTabular: true),
            GlyphIcon(Glyph.down, size: 16, color: color),
          ],
        ),
      ),
    );
  }
}

/// Says which wave is on the screen, and goes to another.
class WaveJump extends StatelessWidget {
  const WaveJump(this.tasks, this.scroll, {super.key, this.isInRow = false});

  final GoalTasks tasks;
  final GoalScroll scroll;
  final bool isInRow;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: scroll.at,
    builder: (context, at, _) {
      final place = tasks.waves.indexWhere((wave) => wave.wave == (at ?? tasks.current));
      final words = 'Wave ${place < 0 ? 1 : place + 1} of ${tasks.waves.length}';
      void open() => openWaves(
        context,
        tasks,
        at: at ?? tasks.current,
        onPick: (wave) => scroll.goToWave(context, wave).ignore(),
      ).ignore();
      if (!isInRow) return BarPill(words, id: 'wave-jump', onTap: open);
      return Press(
        id: 'wave-jump',
        onTap: open,
        corner: Corner.tag,
        builder: (context, _) {
          final color = Palette.of(context).link;
          return Container(
            constraints: const BoxConstraints(minHeight: Measure.hit),
            padding: const EdgeInsets.symmetric(horizontal: Space.related),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: Space.inside,
              children: [
                Flexible(child: Words(words, TypeStyle.metaStrong, color: color, isTabular: true)),
                GlyphIcon(Glyph.down, size: 16, color: color),
              ],
            ),
          );
        },
      );
    },
  );
}

/// A wave with its tasks, or the finished waves in a line.
class _Block extends StatelessWidget {
  const _Block(this.tasks, this.scroll, this.block, {super.key});

  final GoalTasks tasks;
  final GoalScroll scroll;
  final GoalBlock block;

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), sides = Sides.of(context), sticks = !room.isShort && !room.isLargeText;
    void toggle() {
      Haptic.choose.play();
      tasks.toggle(block);
    }

    switch (block) {
      case FinishedBlock(:final title, :final tasks, :final isOpen):
        return SliverToBoxAdapter(
          child: FoldHeading(
            title,
            id: 'finished',
            isOpen: isOpen,
            isDone: true,
            count: tasksWords(tasks),
            hint: isOpen ? 'Hides its waves' : 'Shows its waves',
            onTap: toggle,
          ),
        );
      case final WaveBlock wave:
        final step = wave.isNested ? Space.item : 0.0, indent = step + (wave.title == null ? 0 : Space.item);
        Widget inside(double by, Widget child) =>
            by == 0 ? child : Sides(left: sides.left + by, right: sides.right, child: child);
        final heading = wave.title == null
            ? null
            : inside(
                step,
                FoldHeading(
                  wave.title!,
                  id: wave.id,
                  isOpen: wave.isOpen,
                  isDone: wave.isDone,
                  count: wave.count,
                  hint: wave.isOpen ? 'Hides its tasks' : 'Shows its tasks',
                  onTap: wave.canFold ? toggle : null,
                ),
              );
        return SliverMainAxisGroup(
          slivers: [
            if (heading != null) sticks ? PinnedHeaderSliver(child: heading) : SliverToBoxAdapter(child: heading),
            if (wave.entries.isNotEmpty)
              SliverList.builder(
                itemCount: wave.entries.length,
                findChildIndexCallback: (key) => switch (key) {
                  ValueKey<String>(:final value) => switch (wave.entries.indexWhere((entry) => entry.id == value)) {
                    -1 => null,
                    final place => place,
                  },
                  _ => null,
                },
                itemBuilder: (context, place) =>
                    KeyedSubtree(
                      key: ValueKey(wave.entries[place].id),
                      child: inside(indent, _entry(context, wave.entries[place])),
                    ),
              ),
            if (wave.stopsHere)
              SliverToBoxAdapter(child: inside(indent, const _StopsHere())),
          ],
        );
    }
  }

  Widget _entry(BuildContext context, GoalEntry entry) => switch (entry) {
    TaskEntry(:final task, :final isAfter, :final isLeaving, :final isNew) => LiveRow(
      isNew: isNew,
      isLeaving: isLeaving,
      scroll: scroll.scroll,
      lid: () => scroll.lid,
      child: TaskLine(
        task,
        tasks.mac,
        isAfter: isAfter,
        onTap: () => Frame.read(context).push(TaskPlace(tasks.mac.id, task.ref)),
      ),
    ),
    final FoldEntry fold => _Fold(
      fold,
      onTap: () {
        Haptic.choose.play();
        tasks.unfold(fold);
      },
    ),
    ReadingEntry(:final count, :final more) => switch (more) {
      final more? => MoreRows(more, key: ValueKey(count), child: SkeletonRows(count: count.clamp(1, 3))),
      null => SkeletonRows(count: count.clamp(1, 3)),
    },
  };
}

/// Where the goal waits for the owner after a wave.
class _StopsHere extends StatelessWidget {
  const _StopsHere();

  @override
  Widget build(BuildContext context) {
    final color = Palette.of(context).shades(Tone.goal).color;
    return Padding(
      padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
      child: MergeSemantics(
        child: Semantics(
          identifier: 'stops-here',
          container: true,
          child: Row(
            spacing: Space.item,
            children: [
              GlyphIcon(Glyph.flag, color: color),
              Expanded(child: Words('Stops here for your review', TypeStyle.meta, color: color)),
            ],
          ),
        ),
      ),
    );
  }
}

/// `6 done`, over the rows it stands for.
class _Fold extends StatelessWidget {
  const _Fold(this.fold, {required this.onTap});

  final FoldEntry fold;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: fold.id,
      onTap: onTap,
      label: fold.words,
      value: fold.isOpen ? 'open' : 'closed',
      hint: fold.isOpen ? 'Hides them' : 'Shows them',
      builder: (context, isPressed) => Container(
        constraints: const BoxConstraints(minHeight: Measure.button),
        color: isPressed ? palette.sunken : null,
        padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(fold.group.glyph, color: palette.shades(fold.group.tone).color),
            Expanded(child: Words(fold.words, TypeStyle.strong, color: palette.text, isTabular: true)),
            Turning(isOpen: fold.isOpen),
          ],
        ),
      ),
    );
  }
}
