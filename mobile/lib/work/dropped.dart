import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../models/json.dart';
import '../models/later.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../store/mac_store.dart';
import '../store/settings.dart';
import '../theme/motion.dart';

extension Reopens on MacStore {
  /// Macs from before it could be done don't say so.
  bool get canReopenIssues => mac?.features.contains('reopen') ?? false;
}

/// A backlog item this iPhone dropped, which can be reopened for the rest of the day.
class DroppedIssue {
  DroppedIssue(this.mac, this.issue, this.at);

  static DroppedIssue from(Json json) =>
      DroppedIssue(json['mac']! as String, IssueRow(json['issue']! as Json), dateOf(json['at']));

  /// The Mac's id.
  final String mac;
  final IssueRow issue;
  final DateTime at;
  final deed = Deed();

  String get id => '$mac ${issue.ref}';
  Json get json => {'mac': mac, 'issue': issue.json, 'at': at.toUtc().toIso8601String()};
}

/// What was dropped from the backlogs here today. A Mac doesn't list it.
class DroppedList extends ChangeNotifier {
  DroppedList(this._settings) : _all = _saved(_settings);

  static const _name = 'dropped-items';

  final Settings _settings;
  List<DroppedIssue> _all;

  static List<DroppedIssue> _saved(Settings settings) {
    try {
      return [
        for (final one in settings[_name] as List<Object?>? ?? const []) DroppedIssue.from(one! as Json),
      ];
    } on Object {
      return [];
    }
  }

  /// Today's, the last one first.
  List<DroppedIssue> get today {
    final now = clock.now();
    return [
      for (final one in _all)
        if (one.at.toLocal() case final at when at.year == now.year && at.month == now.month && at.day == now.day) one,
    ];
  }

  /// Keeps it, and gives what Undo needs. Null when its Mac can't take it back.
  DroppedIssue? add(MacStore mac, IssueRow issue) {
    if (!mac.canReopenIssues) return null;
    final one = DroppedIssue(mac.id, issue, clock.now());
    _keep([one, ...today.where((other) => other.id != one.id)]);
    return one;
  }

  /// It's in its backlog again.
  void remove(String mac, String ref) => _keep([
    for (final one in _all)
      if (one.mac != mac || one.issue.ref != ref) one,
  ]);

  Future<void> reopen(DroppedIssue one, MacStore mac) => one.deed.ask(
    Doing.reopen,
    Act.reopenIssue(one.issue.ref),
    mac,
    caught: (error) => switch (error) {
      // It was opened somewhere else.
      Refused(code: RefusalCode.alreadyHandled) => () {
        remove(one.mac, one.issue.ref);
        return true;
      }(),
      _ => false,
    },
    then: (_) {
      Haptic.press.play();
      remove(one.mac, one.issue.ref);
    },
  );

  void _keep(List<DroppedIssue> all) {
    _all = all;
    _settings[_name] = [for (final one in all) one.json];
    notifyListeners();
  }
}
