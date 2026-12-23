import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../api/read.dart';
import '../frame/lost.dart';
import '../models/json.dart';
import '../models/needs.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'deed.dart';
import 'doing.dart';

/// A question Taskboard answered for the owner, and taking its answer back.
class HandledEntry {
  HandledEntry(this.mac, this.item);

  final MacStore mac;
  final Handled item;
  final deed = Deed();
  var _isPulled = false;

  String get id => '${mac.id} ${item.id}';
  bool get isPulled => _isPulled;

  Future<void> pullBack() => deed.ask(
    Doing.pullBack,
    Act.pullBack(item.id),
    mac,
    then: (_) {
      _isPulled = true;
      Haptic.sent.play();
    },
  );
}

class _Source {
  _Source(this.mac) : page = mac.handled();

  final MacStore mac;
  final Detail<Paged<Handled>> page;

  /// What came after the first page.
  final older = <Handled>[];
  String? _next;
  var _hasRead = false;

  String? get cursor => _hasRead ? _next : page.value?.next;

  Future<void> more() async {
    final cursor = this.cursor;
    if (cursor == null || !mac.isConnected) return;
    try {
      final more = await mac.read(Read.handled(before: cursor));
      older.addAll(more.items);
      _next = more.next;
      _hasRead = true;
    } on MacError {
      // It's asked again when the end of the list is reached again.
    }
  }
}

/// The questions Taskboard answered for the owner, from every shown Mac, the newest first.
class HandledList extends ChangeNotifier {
  var _sources = <_Source>[];
  final _entries = <String, HandledEntry>{};
  var _isLoadingMore = false;
  var _isOver = false;

  void follow(List<MacStore> macs) {
    final before = _sources;
    _sources = [
      for (final mac in macs)
        before.where((one) => identical(one.mac, mac)).firstOrNull ?? (_Source(mac)..page.addListener(notifyListeners)),
    ];
    for (final source in before) {
      if (!_sources.contains(source)) source.page.dispose();
    }
  }

  List<HandledEntry> get rows {
    final rows = <String, HandledEntry>{};
    for (final source in _sources) {
      for (final item in [...?source.page.value?.items, ...source.older]) {
        rows.putIfAbsent('${source.mac.id} ${item.id}', () => _entry(source.mac, item));
      }
      // One that was pulled back leaves the Mac's list, but says so here first.
      for (final entry in _entries.values) {
        if (entry._isPulled && identical(entry.mac, source.mac)) rows.putIfAbsent(entry.id, () => entry);
      }
    }
    return rows.values.toList()..sort((one, other) => switch (other.item.at.compareTo(one.item.at)) {
      0 => other.id.compareTo(one.id),
      final order => order,
    });
  }

  int get total => _sources.fold(0, (sum, one) => sum + (one.page.value?.total ?? 0));
  bool get isLoading => _sources.any((one) => one.page.value == null && !one.page.isUnreadable && !one.mac.isGone);
  List<MacStore> get unreadable => [
    for (final one in _sources)
      if (one.page.isUnreadable && !one.mac.isGone) one.mac,
  ];
  bool get isUnknown => _sources.isEmpty || _sources.any((one) => one.page.value == null);
  bool get hasMore => _sources.any((one) => one.cursor != null && one.mac.isConnected);

  /// Whether any more came.
  Future<bool> more() async {
    if (_isLoadingMore) return false;
    _isLoadingMore = true;
    final count = _count;
    await Future.wait([for (final source in _sources) source.more()]);
    _isLoadingMore = false;
    if (!_isOver) notifyListeners();
    return _count > count;
  }

  int get _count => _sources.fold(0, (sum, one) => sum + one.older.length);

  Future<void> refresh() => Future.wait([
    for (final source in _sources)
      if (source.mac.isConnected) source.page.refresh(),
  ]);

  HandledEntry _entry(MacStore mac, Handled item) {
    final id = '${mac.id} ${item.id}';
    final old = _entries[id];
    if (old != null && identical(old.mac, mac) && (old.item == item || old._isPulled)) return old;
    final entry = HandledEntry(mac, item);
    entry.deed.addListener(notifyListeners);
    return _entries[id] = entry;
  }

  @override
  void dispose() {
    _isOver = true;
    for (final source in _sources) {
      source.page.dispose();
    }
    for (final entry in _entries.values) {
      entry.deed.dispose();
    }
    super.dispose();
  }
}
