import 'package:flutter/foundation.dart';

import '../models/releases.dart';
import '../models/work.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';

/// What went into a release for one goal, or for none.
typedef WorkGroup = ({String? goal, List<ReleaseWork> work});

/// What went into a release, or will go into the next one, with the names of the goals it was for.
class ReleaseContents extends ChangeNotifier {
  /// `of` is a release's ref, or `unreleased`.
  ReleaseContents(this._mac, {required String of, required String project}) : list = _mac.work(of, project: project) {
    list.addListener(_changed);
    _name();
  }

  /// How much is shown before the owner asks for all of it.
  static const few = 4;

  final MacStore _mac;
  final Listing<ReleaseWork> list;
  final _goals = <String, Detail<Goal>>{};
  var _isAll = false;
  var _isOver = false;

  bool get isAll => _isAll;
  bool get isMore => !_isAll && list.total > few;

  List<WorkGroup> get groups => groupsOf(list.rows, first: _isAll ? null : few);

  /// By goal in the order they came, and what has none at the end.
  static List<WorkGroup> groupsOf(List<ReleaseWork> rows, {int? first}) {
    final byGoal = <String?, List<ReleaseWork>>{};
    for (final row in rows) {
      (byGoal[row.goal] ??= []).add(row);
    }
    final alone = byGoal.remove(null);
    var left = first ?? rows.length;
    final groups = <WorkGroup>[];
    for (final (goal, work) in [for (final one in byGoal.entries) (one.key, one.value), if (alone != null) (null, alone)]) {
      if (left <= 0) break;
      groups.add((goal: goal, work: work.take(left).toList()));
      left -= work.length;
    }
    return groups;
  }

  String titleOf(WorkGroup group) => switch (group.goal) {
    final goal? => _goals[goal]?.value?.name ?? '…',
    null => 'On their own',
  };

  /// Reads the names of the goals that are shown.
  void _name() {
    for (final (:goal, work: _) in groups) {
      if (goal != null) _goals[goal] ??= _mac.goal(goal)..addListener(_tell);
    }
  }

  void _changed() {
    if (_isOver) return;
    _name();
    _tell();
  }

  void _tell() {
    if (!_isOver) notifyListeners();
  }

  Future<void> showAll() async {
    _isAll = true;
    _changed();
    while (!_isOver && list.hasMore && await list.more()) {}
  }

  Future<void> refresh() => list.refresh();

  @override
  void dispose() {
    _isOver = true;
    list.dispose();
    for (final goal in _goals.values) {
      goal.dispose();
    }
    super.dispose();
  }
}
