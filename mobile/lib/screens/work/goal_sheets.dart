import 'package:flutter/widgets.dart';

import '../../models/work.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/palette.dart';
import '../../work/goal_standing.dart';
import '../../work/goal_tasks.dart';
import '../../work/group_look.dart';

/// Which of a goal's tasks to show.
Future<void> openTaskFilter(BuildContext context, GoalTasks tasks, {required ValueChanged<TaskGroup?> onPick}) => openSheet(
  context,
  (context) => ListenableBuilder(
    listenable: tasks,
    builder: (context, _) {
      Widget choice(TaskGroup? group, String title, int count) => Choice(
        title,
        id: 'filter-${group?.name ?? 'all'}',
        glyph: group?.glyph ?? Glyph.backlog,
        tone: group?.tone,
        at: '$count',
        isChosen: tasks.filter == group,
        onTap: () {
          Navigator.of(context).pop();
          onPick(group);
        },
      );
      return SheetFrame(
        'Show tasks',
        id: 'filter',
        children: [
          choice(null, 'All tasks', tasks.goal?.total ?? 0),
          for (final (:group, :count) in tasks.groups) choice(group, group.title, count),
        ],
      );
    },
  ),
);

/// Which of a goal's waves to go to. `at` is the one on the screen.
Future<void> openWaves(BuildContext context, GoalTasks tasks, {required int? at, required ValueChanged<int> onPick}) =>
    openSheet(context, (context) => _WaveSheet(tasks, at: at, onPick: onPick));

class _WaveSheet extends StatefulWidget {
  const _WaveSheet(this.tasks, {required this.at, required this.onPick});

  final GoalTasks tasks;
  final int? at;
  final ValueChanged<int> onPick;

  @override
  State<_WaveSheet> createState() => _WaveSheetState();
}

class _WaveSheetState extends State<_WaveSheet> {
  final _here = GlobalKey();

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (_here.currentContext case final row?) Scrollable.ensureVisible(row, alignment: .5).ignore();
    });
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.tasks,
    builder: (context, _) => SheetFrame(
      'Go to a wave',
      id: 'waves',
      children: [
        for (final stop in widget.tasks.stops)
          KeyedSubtree(
            key: stop.wave.wave == widget.at ? _here : ValueKey(stop.wave.wave),
            child: _choice(context, stop),
          ),
      ],
    ),
  );

  Widget _choice(BuildContext context, WaveStop stop) {
    final wave = stop.wave, filter = widget.tasks.filter;
    final (state, glyph, tone) = filter == null ? _look(wave) : (null, filter.glyph, filter.tone);
    return Choice(
      switch (wave.name) {
        final name? when name.isNotEmpty => '${wave.wave} · $name',
        _ => 'Wave ${wave.wave}',
      },
      id: 'go-wave-${wave.wave}',
      glyph: glyph,
      tone: tone,
      about: state,
      at: filter == null ? GoalTasks.wordsOf(wave) : tasksWords(stop.count),
      isChosen: wave.wave == widget.at,
      onTap: () {
        Navigator.of(context).pop();
        widget.onPick(wave.wave);
      },
    );
  }

  /// What presses most in it.
  static (String, Glyph, Tone) _look(Wave wave) {
    if (wave.done >= wave.total) return ('Done', Glyph.tick, Tone.done);
    bool has(TaskGroup group) => (wave.counts?[group] ?? 0) > 0;
    if (has(TaskGroup.needs)) return ('Needs you', Glyph.question, Tone.needs);
    if (has(TaskGroup.stuck) || wave.failed > 0) return (TaskGroup.stuck.title, Glyph.stop, Tone.failed);
    if (has(TaskGroup.working)) return ('Working', Glyph.work, Tone.working);
    return ('Planned', Glyph.ring, Tone.idle);
  }
}
