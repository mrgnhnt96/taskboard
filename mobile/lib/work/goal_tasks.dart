import 'dart:async';
import 'dart:math';

import 'package:flutter/foundation.dart';

import '../models/mac_event.dart';
import '../models/work.dart';
import '../store/contents.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import '../store/shown.dart';
import 'goal_standing.dart';
import 'group_look.dart';
import 'task_standing.dart';

extension Filters on MacStore {
  /// Macs from before a goal's tasks could be filtered don't say so.
  bool get filtersGoals => mac?.features.contains('goal_filters') ?? false;
}

/// One line under a wave's name.
sealed class GoalEntry {
  const GoalEntry();

  /// Its own among the goal's entries.
  String get id;
}

class TaskEntry extends GoalEntry {
  const TaskEntry(this.task, {this.isAfter = false, this.isLeaving = false, this.isNew = false});

  final TaskRow task;

  /// An earlier wave has work left.
  final bool isAfter;

  /// It no longer belongs here, and closes.
  final bool isLeaving;

  /// It came while the page was open.
  final bool isNew;

  @override
  String get id => 'task-${task.ref}';
}

/// Rows of one group that are folded into a line.
class FoldEntry extends GoalEntry {
  const FoldEntry(this.wave, this.group, this.count, {required this.isOpen});

  final int? wave;
  final TaskGroup group;
  final int count;
  final bool isOpen;

  String get words => group == TaskGroup.done ? '$count done' : '$count more waiting';

  @override
  String get id => 'fold-${wave ?? 'none'}-${group.name}';
}

/// Rows the Mac has and this app doesn't yet. `count` is how many.
class ReadingEntry extends GoalEntry {
  const ReadingEntry(this.wave, this.group, this.count, this.more);

  final int? wave;
  final TaskGroup? group;
  final int count;

  /// Reads the next of them. Null while they can't be read.
  final Future<bool> Function()? more;

  @override
  String get id => 'reading-${wave ?? 'none'}-${group?.name ?? 'all'}';
}

/// A heading of the goal's page, with what's under it.
sealed class GoalBlock {
  const GoalBlock();

  String get id;
}

/// The finished waves the goal began with, in one line.
class FinishedBlock extends GoalBlock {
  const FinishedBlock(this.last, this.tasks, {required this.isOpen});

  final int last;
  final int tasks;
  final bool isOpen;

  String get title => 'Waves 1 to $last';

  @override
  String get id => 'finished';
}

class WaveBlock extends GoalBlock {
  const WaveBlock({
    required this.wave,
    required this.title,
    required this.count,
    required this.isDone,
    required this.isOpen,
    required this.canFold,
    required this.entries,
    this.stopsHere = false,
    this.isNested = false,
  });

  /// Null for the tasks nobody put in a wave, and for a goal of one wave.
  final int? wave;

  /// Null without a heading.
  final String? title;

  /// `6 of 14`. Null when it isn't said.
  final String? count;
  final bool isDone;
  final bool isOpen;
  final bool canFold;
  final bool stopsHere;

  /// It's under the finished waves' line.
  final bool isNested;
  final List<GoalEntry> entries;

  @override
  String get id => 'wave-${wave ?? 'none'}';
}

/// A wave to go to, with how many of its tasks are shown.
typedef WaveStop = ({Wave wave, int number, int count, bool isCurrent});

/// A goal's tasks as its page shows them: in their waves, one group of them, or the ones words find.
class GoalTasks extends ChangeNotifier {
  GoalTasks(this.mac, this.ref) {
    _ear = _Ear(mac, this);
  }

  /// A goal of so many tasks is short enough to just read.
  static const plenty = 12;
  static const _stay = Duration(seconds: 2);
  static const leaving = Duration(milliseconds: 320);

  final MacStore mac;
  final String ref;
  late final _Ear _ear;

  /// Told what changed under a filter, to be read out.
  void Function(String) onNews = (_) {};

  Goal? _goal;
  TaskGroup? _filter;
  final _opened = <String, bool>{};

  /// Every task but the done ones, or all of them where the page doesn't sort them.
  Listing<TaskRow>? _main;
  var _isSorted = false;

  /// The done ones of a wave, read once they're looked at.
  final _done = <int?, Listing<TaskRow>>{};
  Listing<TaskRow>? _filtered;
  final _stays = <String, _Stay>{};
  final _new = <String>{};
  final _timers = <Timer>{};
  var _isHeld = false;
  List<GoalBlock>? _blocks;
  var _isOver = false;

  Goal? get goal => _goal;

  void take(Goal goal) {
    _goal = goal;
    final isSorted = mac.filtersGoals && goal.total > plenty;
    if (_main == null || isSorted != _isSorted) {
      _isSorted = isSorted;
      _main?.dispose();
      _main = _list(isSorted ? {...TaskGroup.values}.difference({TaskGroup.done}) : null);
    }
    // A goal can lose the tasks its filter was for.
    if (!isSorted && _filter != null) filter = null;
    _changed();
  }

  Listing<TaskRow> _list(Set<TaskGroup>? groups, {int? wave}) =>
      mac.tasks(goal: ref, groups: groups, wave: wave)..addListener(_changed);

  void _changed() {
    _blocks = null;
    if (!_isOver) notifyListeners();
  }

  /// The page has the field and the filter.
  bool get canFind => _isSorted;

  /// The groups that have tasks, and the one that's shown.
  List<({TaskGroup group, int count})> get groups => [
    for (final group in TaskGroup.values)
      if (countOf(group) case final count when count > 0 || group == _filter) (group: group, count: count),
  ];

  /// With every task in the same group there's nothing to choose.
  bool get canFilter => canFind && _goal?.counts != null && (_filter != null || groups.length > 1);

  int countOf(TaskGroup group) => _goal?.counts?[group] ?? 0;

  TaskGroup? get filter => _filter;
  set filter(TaskGroup? group) {
    if (group == _filter) return;
    _filter = group;
    _filtered?.dispose();
    _filtered = group == null ? null : _list({group});
    _opened.removeWhere((name, _) => name.startsWith('filtered-'));
    _settle();
    _changed();
  }

  /// A finger is on the list, so nothing closes under it.
  set isHeld(bool isHeld) {
    if (_isHeld == isHeld) return;
    _isHeld = isHeld;
    if (!isHeld) _stays.values.where((stay) => stay.isDue).toList().forEach(_close);
  }

  void toggle(GoalBlock block) {
    switch (block) {
      case FinishedBlock(:final isOpen):
        _opened['finished'] = !isOpen;
      case WaveBlock(:final wave, :final isOpen):
        _opened[_name(wave)] = !isOpen;
    }
    _changed();
  }

  void unfold(FoldEntry fold) {
    _opened[fold.id] = !fold.isOpen;
    _changed();
  }

  String _name(int? wave) => _filter == null ? 'wave-$wave' : 'filtered-$wave';

  /// Opens a wave to go to it, and gives its block's id.
  String reveal(int wave) {
    if (_filter == null && wave <= _folded) _opened['finished'] = true;
    _opened[_name(wave)] = true;
    _changed();
    return 'wave-$wave';
  }

  // Waves

  List<Wave> get waves => _goal?.waves ?? const [];

  /// The wave that's on: the first with work left.
  int? get current => waves.where((wave) => wave.done < wave.total).firstOrNull?.wave;

  /// How many waves at the front go in one line. Two fit as they are.
  int get _folded {
    final done = waves.takeWhile((wave) => wave.done >= wave.total).length;
    return done > 2 && done < waves.length ? done : 0;
  }

  static String titleOf(Wave wave) => switch (wave.name) {
    final name? when name.isNotEmpty => 'Wave ${wave.wave} · $name',
    _ => 'Wave ${wave.wave}',
  };

  static String wordsOf(Wave wave) =>
      wave.done == 0 || wave.done >= wave.total ? tasksWords(wave.total) : '${wave.done} of ${wave.total}';

  int _countIn(Wave wave) => switch (_filter) {
    null => wave.total,
    final group => wave.counts?[group] ?? 0,
  };

  /// The waves there are to go to. Under a filter, those with a task that's shown.
  List<WaveStop> get stops => [
    for (final (index, wave) in waves.indexed)
      if (_countIn(wave) case final count when _filter == null || count > 0)
        (wave: wave, number: index + 1, count: count, isCurrent: wave.wave == current),
  ];

  bool get _foldsFiltered => stops.length > 1 && countOf(_filter!) > plenty;

  /// Whether the page says which wave it's at.
  bool get hasJump => waves.length > 4 && (_filter == null || _foldsFiltered);

  /// The same on its side, where even a short list that's filtered doesn't fit the screen.
  bool get hasSidewaysJump => hasJump || (_filter != null && stops.length > 1);

  // Rows

  List<GoalBlock> get blocks => _blocks ??= _goal == null ? const [] : (_filter == null ? _whole() : _some());

  bool get isLoaded => (_filtered ?? _main)?.isLoaded ?? false;
  Listing<TaskRow>? get _shown => _filtered ?? _main;

  /// Why nothing can be shown.
  bool get isUnreadable => _shown?.isUnreadable ?? false;

  /// The first task that failed, as far as they're known.
  String? get failed => _main?.rows
      .where((task) => TaskStage.of(task) == TaskStage.failed || TaskStage.of(task) == TaskStage.closed)
      .firstOrNull
      ?.ref;

  Future<void> refresh() =>
      Future.wait([?_main?.refresh(), ?_filtered?.refresh(), for (final list in _done.values) list.refresh()]);

  List<GoalBlock> _whole() {
    final folded = _folded, open = _opened['finished'] ?? false;
    final numbers = {for (final wave in waves) wave.wave};
    final loose = _rowsOf(_main!, (task) => !numbers.contains(task.wave));
    return [
      if (folded > 0)
        FinishedBlock(folded, waves.take(folded).fold(0, (sum, wave) => sum + wave.total), isOpen: open),
      for (final (index, wave) in waves.indexed)
        if (index >= folded || open) _wave(wave, isNested: index < folded),
      if (_looseCount > 0 || loose.isNotEmpty || waves.isEmpty)
        WaveBlock(
          wave: null,
          title: null,
          count: null,
          isDone: false,
          isOpen: true,
          canFold: false,
          entries: _entries(null, loose, _looseCounts, total: _looseCount),
        ),
    ];
  }

  int get _looseCount => _goal!.total - waves.fold(0, (sum, wave) => sum + wave.total);

  int Function(TaskGroup)? get _looseCounts => switch (_goal!.counts) {
    final all? => (group) => all[group] - waves.fold(0, (sum, wave) => sum + (wave.counts?[group] ?? 0)),
    null => null,
  };

  WaveBlock _wave(Wave wave, {required bool isNested}) {
    final canFold = waves.length > 1, isDone = wave.done >= wave.total;
    final isOpen = !canFold || (_opened['wave-${wave.wave}'] ?? (!isDone && (_goal!.total <= 20 || _isBusy(wave))));
    final counts = wave.counts;
    return WaveBlock(
      wave: wave.wave,
      title: canFold ? titleOf(wave) : null,
      count: canFold ? wordsOf(wave) : null,
      isDone: isDone,
      isOpen: isOpen,
      canFold: canFold,
      stopsHere: wave.stopAfter && !isDone,
      isNested: isNested,
      entries: isOpen
          ? _entries(
              wave.wave,
              _rowsOf(_main!, (task) => task.wave == wave.wave),
              counts == null ? null : (group) => counts[group],
              total: wave.total,
            )
          : const [],
    );
  }

  bool _isBusy(Wave wave) => switch (wave.counts) {
    final counts? => counts[TaskGroup.needs] + counts[TaskGroup.stuck] + counts[TaskGroup.working] > 0,
    null => _main!.rows.any(
      (task) => task.wave == wave.wave && (TaskStage.of(task).isLive || task.failed),
    ),
  };

  /// A wave's rows. In a long goal what presses is first, and what waits and what's done are folded.
  List<GoalEntry> _entries(
    int? wave,
    List<TaskEntry> rows,
    int Function(TaskGroup)? counts, {
    required int total,
  }) {
    if (!_isSorted || counts == null) {
      return [...rows, ?_reading(_main!, wave, null, total - rows.length)];
    }
    List<TaskEntry> of(TaskGroup group) => [
      for (final row in rows)
        if (_groupOf(row.task) == group) row,
    ];
    final waiting = of(TaskGroup.waiting), waits = max(counts(TaskGroup.waiting), waiting.length);
    final done = counts(TaskGroup.done);
    final live = [for (final group in _pressing) ...of(group)];
    final pressing = _pressing.fold(0, (sum, group) => sum + counts(group));
    final others = pressing + waits;
    final foldsWaiting = waits > 5 && pressing + done > 0;
    final foldsDone = done > 2 && others > 0;
    final waitFold = FoldEntry(wave, TaskGroup.waiting, waits - 4, isOpen: _opened['fold-${wave ?? 'none'}-waiting'] ?? false);
    final doneFold = FoldEntry(wave, TaskGroup.done, done, isOpen: _opened['fold-${wave ?? 'none'}-done'] ?? false);
    return [
      ...live,
      ?_reading(_main!, wave, null, pressing - live.length),
      if (foldsWaiting) ...[
        ...waiting.take(4),
        waitFold,
        if (waitFold.isOpen) ...waiting.skip(4),
      ] else
        ...waiting,
      if (!foldsWaiting || waitFold.isOpen) ?_reading(_main!, wave, TaskGroup.waiting, waits - waiting.length),
      if (foldsDone) doneFold,
      if (done > 0 && (!foldsDone || doneFold.isOpen)) ..._doneOf(wave, done),
    ];
  }

  static const _pressing = [TaskGroup.needs, TaskGroup.stuck, TaskGroup.working];

  List<GoalEntry> _doneOf(int? wave, int count) {
    final list = _done.putIfAbsent(wave, () => _list({TaskGroup.done}, wave: wave));
    final numbers = {for (final wave in waves) wave.wave};
    // Without a wave to ask for, it's every done task, and the ones in a wave are left out.
    final rows = _rowsOf(list, (task) => wave == null ? !numbers.contains(task.wave) : task.wave == wave);
    return [...rows, ?_reading(list, wave, TaskGroup.done, count - rows.length)];
  }

  ReadingEntry? _reading(Listing<TaskRow> list, int? wave, TaskGroup? group, int missing) {
    if (missing <= 0 || list.isLoaded && !list.hasMore) return null;
    return ReadingEntry(wave, group, max(1, missing), list.hasMore && mac.isConnected ? list.more : null);
  }

  List<GoalBlock> _some() {
    final list = _filtered!, folds = _foldsFiltered;
    final numbers = {for (final wave in waves) wave.wave};
    final loose = _rowsOf(list, (task) => !numbers.contains(task.wave));
    final looseCount = _looseCounts?.call(_filter!) ?? 0;
    return [
      for (final wave in waves)
        if ((_rowsOf(list, (task) => task.wave == wave.wave), _countIn(wave)) case (
          final rows,
          final count,
        ) when rows.isNotEmpty || count > 0)
          if (_opened['filtered-${wave.wave}'] ?? true case final isOpen)
            WaveBlock(
              wave: wave.wave,
              title: waves.length > 1 ? titleOf(wave) : null,
              count: folds ? tasksWords(count) : null,
              isDone: false,
              isOpen: isOpen || !folds,
              canFold: folds,
              entries: isOpen || !folds ? [...rows, ?_reading(list, wave.wave, _filter, count - rows.length)] : const [],
            ),
      if (loose.isNotEmpty || looseCount > 0)
        WaveBlock(
          wave: null,
          title: null,
          count: null,
          isDone: false,
          isOpen: true,
          canFold: false,
          entries: [...loose, ?_reading(list, null, _filter, looseCount - loose.length)],
        ),
    ];
  }

  // What changes while it's looked at

  TaskGroup? _groupOf(TaskRow task) => _stays[task.ref]?.group ?? task.group;

  List<TaskEntry> _rowsOf(Listing<TaskRow> list, bool Function(TaskRow) belongs) {
    final listed = {for (final task in list.rows) task.ref: task};
    final rows = [...list.rows];
    for (final stay in _stays.values) {
      // One that's still listed keeps its place. One that isn't goes back to where it was.
      if (!identical(stay.list, list) || listed.containsKey(stay.task.ref)) continue;
      final before = stay.above.lastIndexWhere((ref) => rows.any((task) => task.ref == ref));
      final at = before < 0 ? 0 : rows.indexWhere((task) => task.ref == stay.above[before]) + 1;
      rows.insert(at, stay.task);
    }
    final on = current;
    return [
      for (final task in rows)
        // One that still stays where it was isn't also where it goes.
        if (belongs(task) && identical(_stays[task.ref]?.list ?? list, list))
          TaskEntry(
            task,
            isAfter: on != null && (task.wave ?? on) > on,
            isLeaving: _stays[task.ref]?.isLeaving ?? false,
            isNew: _new.contains(task.ref),
          ),
    ];
  }

  void _hear(TaskRow task) {
    if (!_isSorted) return;
    final group = task.group, stay = _stays[task.ref];
    if (stay != null) {
      stay.task = task;
      if (group == stay.group && !stay.isLeaving) {
        // It's back before it left.
        stay.timer?.cancel();
        _stays.remove(task.ref);
      }
      return;
    }
    for (final list in [?_shown, if (_filter == null) ..._done.values]) {
      final at = list.rows.indexWhere((row) => row.ref == task.ref);
      if (at < 0) continue;
      final was = list.rows[at].group;
      if (was == null || was == group) return;
      final now = _Stay(task, was, list, [for (final row in list.rows.take(at)) row.ref]);
      now.timer = Timer(_stay, () => _isHeld ? now.isDue = true : _close(now));
      _stays[task.ref] = now;
      if (_filter case final filter?) {
        final words = TaskStage.of(task).look(task, mac).words;
        onNews('${task.title}: $words. ${filter.title}, ${max(0, countOf(filter) - 1)}');
      }
      return;
    }
    if (_shown?.isLoaded ?? false) _arrive(task.ref);
  }

  void _arrive(String ref) {
    _new.add(ref);
    _later(const Duration(seconds: 1), () => _new.remove(ref));
  }

  void _close(_Stay stay) {
    stay.isLeaving = true;
    _changed();
    _later(leaving, () {
      _stays.remove(stay.task.ref);
      // It opens where it belongs now.
      if (_filter == null) _arrive(stay.task.ref);
      _changed();
    });
  }

  void _later(Duration time, VoidCallback then) {
    late final Timer timer;
    timer = Timer(time, () {
      _timers.remove(timer);
      then();
    });
    _timers.add(timer);
  }

  void _settle() {
    for (final stay in _stays.values) {
      stay.timer?.cancel();
    }
    for (final timer in _timers) {
      timer.cancel();
    }
    _timers.clear();
    _stays.clear();
    _new.clear();
  }

  @override
  void dispose() {
    _isOver = true;
    _settle();
    _ear.dispose();
    _main?.dispose();
    _filtered?.dispose();
    for (final list in _done.values) {
      list.dispose();
    }
    super.dispose();
  }
}

/// A row that no longer belongs where it's shown, and stays a moment so the owner sees what became of it.
class _Stay {
  _Stay(this.task, this.group, this.list, this.above);

  TaskRow task;

  /// Where it was.
  final TaskGroup group;
  final Listing<TaskRow> list;

  /// The rows over it, to know its place.
  final List<String> above;
  Timer? timer;
  var isDue = false;
  var isLeaving = false;
}

/// Hears what a task became before the lists let go of it.
class _Ear extends Shown {
  _Ear(super.store, this._tasks) {
    store.show(this);
  }

  final GoalTasks _tasks;

  @override
  bool get hasContent => true;

  @override
  Future<bool> load() async => true;

  @override
  void take(MacEvent event) {
    if (event case TaskChanged(:final task) when task.goal?.ref == _tasks.ref || _tasks._stays.containsKey(task.ref)) {
      _tasks._hear(task);
    }
  }
}
