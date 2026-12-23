import 'dart:convert';
import 'dart:math';

import '../api/mac_error.dart';
import '../api/read.dart';
import '../models/json.dart';
import '../models/mac_event.dart';
import 'shown.dart';

/// What an event means for a list.
sealed class Change<T extends Row> {
  const Change();
}

/// The row as it is now, and whether it belongs in this list.
class RowNow<T extends Row> extends Change<T> {
  const RowNow(this.item, {this.belongs = true});

  final T item;
  final bool belongs;
}

class RowGone<T extends Row> extends Change<T> {
  const RowGone(this.id);
  final Object id;
}

/// It changed in a way only another read can tell.
class Unclear<T extends Row> extends Change<T> {
  const Unclear();
}

/// A list of rows that fills a page at a time, or to its end by itself when it `isWhole`. Events change its rows
/// without another read, except where only the Mac knows a new row's place.
class Listing<T extends Row> extends Shown {
  Listing(super.store, this._list, {this._comesFirst, this._isWhole = false, required this._change}) {
    if (store.saved.read(_list.page().target) case final body?) {
      try {
        _fill(_list.page().value(body));
      } on MacError {
        // An older version of the app may have saved it.
      }
    }
    store.show(this);
  }

  final ListRead<T> _list;
  final Change<T>? Function(MacEvent) _change;

  /// The list's order, when the rows tell it. Else rows stay where they are, and a new one means another read.
  final bool Function(T, T)? _comesFirst;

  /// What's said of it has to be true of every row, so all its pages are read.
  final bool _isWhole;

  /// Told what the Mac lists, each time it was read.
  void Function(List<T>) onRead = (_) {};

  var _rows = <T>[];
  var _total = 0;
  String? _next;
  var _isLoaded = false;
  var _isLoadingMore = false;

  /// What arrived while a read was on. The answer may be older, so it's applied again on top.
  final _meanwhile = <Change<T>>[];
  var _reads = 0;

  List<T> get rows => List.unmodifiable(_rows);

  /// How many there are on the Mac, the ones not loaded included.
  int get total => _total;

  /// False until it was ever read: an empty list isn't the same as one nobody has seen.
  bool get isLoaded => _isLoaded;
  bool get isLoadingMore => _isLoadingMore;
  bool get hasMore => _next != null;

  @override
  bool get hasContent => _isLoaded;

  @override
  void take(MacEvent event) {
    if (event is Reset) {
      want();
      return catchUp();
    }
    final change = _change(event);
    if (change == null) return;
    if (_reads > 0) _meanwhile.add(change);
    final count = _rows.length;
    _apply(change);
    // What's gone must not be back when the app is closed before it saves.
    if (_rows.length < count) save();
    changed();
    catchUp();
  }

  /// Loads the next page, and says whether it came. Call it as the last rows come into view.
  Future<bool> more() async {
    final cursor = _next;
    if (cursor == null || _isLoadingMore || isGone) return false;
    _isLoadingMore = true;
    _reads += 1;
    changed();
    final page = await _fetch(_list.page(cursor: cursor));
    // When the list was read afresh meanwhile, this page may not follow on it.
    if (page != null && _next == cursor) {
      final shown = {for (final row in _rows) row.id};
      _rows.addAll(page.items.where((item) => !shown.contains(item.id)));
      _total = page.total;
      _next = page.next;
      _catchUpRows();
    }
    _isLoadingMore = false;
    _readEnded();
    changed();
    return page != null;
  }

  @override
  void save() {
    if (!_isLoaded) return;
    final page = Paged(items: _rows, total: _total, next: _next);
    store.saved.write(_list.page().target, utf8.encode(jsonEncode(page.toJson())));
  }

  @override
  Future<bool> load() async {
    // As many as are shown, so scrolling isn't undone.
    final limit = _rows.length > 30 ? min(_rows.length, 100) : null;
    _reads += 1;
    var page = await _fetch(_list.page(limit: limit));
    if (_isWhole && page?.next != null) {
      // With nothing on the screen yet, the first rows don't wait for the rest.
      if (!_isLoaded) {
        _keep(page!);
        changed();
      }
      page = await _readOn(page!);
    }
    if (page != null) _keep(page);
    _readEnded();
    changed();
    if (page == null) return Shown.isFinal(trouble);
    if (!isGone) onRead(rows);
    return true;
  }

  /// The page with all that come after it, or null when one didn't come: what was known before is better than a part.
  Future<Paged<T>?> _readOn(Paged<T> first) async {
    final rows = {for (final row in first.items) row.id: row};
    var last = first;
    while (last.next != null) {
      if (isGone) return null;
      final page = await _fetch(_list.page(limit: 100, cursor: last.next));
      if (page == null) return null;
      for (final row in page.items) {
        rows.putIfAbsent(row.id, () => row);
      }
      last = page;
    }
    return Paged(items: [...rows.values], total: last.total, next: null);
  }

  void _keep(Paged<T> page) {
    _fill(page);
    _catchUpRows();
    save();
  }

  Future<Paged<T>?> _fetch(Read<Paged<T>> read) async {
    try {
      final page = await store.read(read);
      failed(null);
      return page;
    } on MacError catch (error) {
      failed(error);
      return null;
    }
  }

  void _readEnded() {
    _reads -= 1;
    if (_reads == 0) _meanwhile.clear();
  }

  void _fill(Paged<T> page) {
    _rows = [...page.items];
    _total = page.total;
    _next = page.next;
    _isLoaded = true;
  }

  void _catchUpRows() => _meanwhile.forEach(_apply);

  void _apply(Change<T> change) {
    switch (change) {
      case RowNow(:final item, belongs: true):
        _place(item);
      case RowNow(:final item):
        _remove(item.id);
      case RowGone(:final id):
        _remove(id);
      case Unclear():
        want();
    }
  }

  void _place(T item) {
    final place = _rows.indexWhere((row) => row.id == item.id);
    final (isNew, comesFirst) = (place < 0, _comesFirst);
    if (comesFirst == null) {
      isNew ? want() : _rows[place] = item;
      return;
    }
    if (!isNew) _rows.removeAt(place);
    final before = _rows.indexWhere((row) => comesFirst(item, row));
    final at = before < 0 ? _rows.length : before;
    // A new one past the last row that's loaded comes with its page.
    if (!isNew || at < _rows.length || _next == null) _rows.insert(at, item);
    // Without a row for it, only the Mac knows whether it counted already.
    if (isNew) _next == null ? _total += 1 : want();
  }

  void _remove(Object id) {
    final place = _rows.indexWhere((row) => row.id == id);
    if (place < 0) return;
    _rows.removeAt(place);
    _total = max(_rows.length, _total - 1);
  }
}
