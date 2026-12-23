import 'package:flutter/widgets.dart' hide Row;

import '../models/json.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import 'frame.dart';
import 'lost.dart';

/// A row, and the Mac it's on.
class Placed<T extends Row> {
  const Placed(this.mac, this.item);

  final MacStore mac;
  final T item;

  /// Two Macs have the same refs.
  String get id => '${mac.id} ${item.id}';
}

/// One list out of the same list on each Mac that's shown.
class Together<T extends Row> extends ChangeNotifier {
  /// `comesFirst` is each Mac's own order, so a page that comes later joins at the end.
  Together(this._make, {required this._comesFirst, this._onRead});

  final Listing<T> Function(MacStore) _make;
  final bool Function(T, T) _comesFirst;

  /// Told what a Mac lists, each time it was read.
  final void Function(MacStore, List<T>)? _onRead;
  var _lists = <(MacStore, Listing<T>)>[];
  List<Placed<T>>? _rows;

  /// Keeps the lists of the Macs that are still shown. One that was connected again is another store.
  void follow(List<MacStore> macs) {
    final before = _lists;
    if (before.length == macs.length && macs.indexed.every((one) => identical(before[one.$1].$1, one.$2))) return;
    _lists = [
      for (final mac in macs)
        before.where((one) => identical(one.$1, mac)).firstOrNull ?? (mac, _listing(mac)),
    ];
    for (final (mac, list) in before) {
      if (!macs.any((shown) => identical(shown, mac))) list.dispose();
    }
    _rows = null;
  }

  Listing<T> _listing(MacStore mac) {
    final list = _make(mac)..addListener(_changed);
    if (_onRead case final onRead?) list.onRead = (rows) => onRead(mac, rows);
    return list;
  }

  void _changed() {
    _rows = null;
    notifyListeners();
  }

  /// Each Mac's rows stay in the order it gave them; `comesFirst` only settles whose is next.
  List<Placed<T>> get rows => _rows ??= _merged();

  List<Placed<T>> _merged() {
    final rest = [for (final (mac, list) in _lists) (mac: mac, rows: list.rows, next: [0])];
    final all = <Placed<T>>[];
    while (true) {
      ({MacStore mac, List<int> next, List<T> rows})? first;
      for (final one in rest) {
        if (one.next[0] == one.rows.length) continue;
        if (first == null || _comesFirst(one.rows[one.next[0]], first.rows[first.next[0]])) first = one;
      }
      if (first == null) return all;
      all.add(Placed(first.mac, first.rows[first.next[0]++]));
    }
  }

  /// All of one Mac's rows. Null while there may be more than what's known.
  List<T>? wholeOf(MacStore mac) => switch (_lists.where((one) => identical(one.$1, mac)).firstOrNull) {
    (_, final list) when list.isLoaded && !list.hasMore => list.rows,
    _ => null,
  };

  int get total => _lists.fold(0, (sum, one) => sum + one.$2.total);

  /// A first read is on its way.
  bool get isLoading => _lists.any((one) => !one.$2.isLoaded && !one.$2.isUnreadable && !one.$1.isGone);

  /// The Macs whose list came in a way this app can't read, or not at all.
  List<MacStore> get unreadable => [
    for (final (mac, list) in _lists)
      if (list.isUnreadable && !mac.isGone) mac,
  ];

  /// A Mac that can't be reached never said what it has, so nothing can be said of it.
  bool get isUnknown => _lists.isEmpty || _lists.any((one) => !one.$2.isLoaded);
  bool get hasMore => _lists.any((one) => one.$2.hasMore && one.$1.isConnected);

  /// Whether any more came.
  Future<bool> more() async {
    final came = await Future.wait([
      for (final (mac, list) in _lists)
        if (list.hasMore && mac.isConnected) list.more(),
    ]);
    return came.contains(true);
  }

  Future<void> refresh() => Future.wait([
    for (final (mac, list) in _lists)
      if (mac.isConnected) list.refresh(),
  ]);

  @override
  void dispose() {
    for (final (_, list) in _lists) {
      list.dispose();
    }
    super.dispose();
  }
}

/// Keeps a list to the Macs that are shown, for as long as it's on the screen.
class Following<T extends Row> extends StatefulWidget {
  const Following({super.key, this.on, required this.make, required this.comesFirst, required this.builder});

  /// The one Mac whose rows these are, whatever Macs are shown.
  final String? on;

  final Listing<T> Function(MacStore) make;
  final bool Function(T, T) comesFirst;
  final Widget Function(BuildContext context, Together<T> list) builder;

  @override
  State<Following<T>> createState() => _FollowingState<T>();
}

class _FollowingState<T extends Row> extends State<Following<T>> {
  late final _together = Together<T>(widget.make, comesFirst: widget.comesFirst);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final frame = Frame.of(context);
    _together.follow(widget.on == null ? frame.shown : [?frame.macs[widget.on!]]);
  }

  @override
  void dispose() {
    _together.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // A Mac that's lost or found changes what the list can say.
    Frame.of(context);
    return ListenableBuilder(listenable: _together, builder: (context, _) => widget.builder(context, _together));
  }
}
