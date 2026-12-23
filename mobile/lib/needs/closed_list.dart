import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../frame/times.dart';
import '../frame/together.dart';
import '../models/needs.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'back.dart';
import 'deed.dart';
import 'doing.dart';
import 'held.dart';

/// A to-do that was closed, and opening it again.
class ClosedEntry {
  ClosedEntry(this.mac, this.item);

  final MacStore mac;
  final ClosedTodo item;
  final deed = Deed();
  var _isOpen = false;

  String get id => '${mac.id} ${item.id}';
  bool get _isBusy => deed.doing != null || deed.failure != null;

  /// `then` is told once it waits on the owner again.
  Future<void> reopen({void Function()? then}) => deed.ask(
    Doing.reopen,
    Act.reopen(item.ref),
    mac,
    caught: (error) => switch (error) {
      // It was opened somewhere else.
      Refused(code: RefusalCode.conflict) => _isOpen = true,
      _ => false,
    },
    then: (_) {
      _isOpen = true;
      Haptic.press.play();
      then?.call();
    },
  );
}

/// The to-dos the owner closed today without doing them, from every shown Mac that can reopen them.
class ClosedList extends ChangeNotifier {
  ClosedList() {
    _list.addListener(notifyListeners);
  }

  final _list = Together<ClosedTodo>((mac) => mac.closed(), comesFirst: (one, other) => one.at.isAfter(other.at));

  /// Those whose closing was undone, which their Mac may not have listed yet.
  final _undone = <ClosedEntry>[];
  final _entries = <String, ClosedEntry>{};

  void follow(List<MacStore> macs) => _list.follow([
    for (final mac in macs)
      if (mac.canReopen) mac,
  ]);

  Future<void> refresh() => _list.refresh();
  bool get hasMore => _list.hasMore;
  Future<bool> more() => _list.more();

  List<ClosedEntry> get rows {
    final listed = [
      for (final one in _list.rows)
        if (_isToday(one.item.at, one.mac))
          if (_entry(one.mac, one.item) case final entry when !entry._isOpen) entry,
    ];
    return [
      for (final one in _undone)
        if (one.deed.failure != null && !listed.any((entry) => entry.id == one.id)) one,
      ...listed,
    ];
  }

  /// Opens what was just closed.
  Future<void> undo(ClosedTodo item, MacStore mac) async {
    final listed = _list.rows.where((one) => identical(one.mac, mac) && one.item.ref == item.ref).firstOrNull;
    final entry = _entry(mac, listed?.item ?? item);
    _undone
      ..removeWhere((one) => one.id == entry.id)
      ..add(entry);
    await entry.reopen();
  }

  ClosedEntry _entry(MacStore mac, ClosedTodo item) {
    final id = '${mac.id} ${item.id}';
    final old = _entries[id];
    if (old != null && identical(old.mac, mac) && (old.item == item || old._isBusy)) return old;
    final entry = ClosedEntry(mac, item);
    entry.deed.addListener(notifyListeners);
    return _entries[id] = entry;
  }

  /// A day is over at the Mac's own midnight.
  static bool _isToday(DateTime date, MacStore mac) =>
      daysTo(mac.onItsClock(date), from: mac.onItsClock(clock.now())) == 0;

  @override
  void dispose() {
    _list.dispose();
    for (final entry in _entries.values) {
      entry.deed.dispose();
    }
    super.dispose();
  }
}
