import 'dart:collection';

import 'package:taskboard_phone/models/json.dart';

/// JSON that knows which of its fields were read, so a test can tell what an app drops.
class Spy extends MapBase<String, Object?> {
  Spy(this._json, [this._at = '']);

  final Json _json;
  final String _at;
  final _read = <String>{};
  late final Map<String, Object?> _inside = _json.map((name, value) => MapEntry(name, _spied(value, '$_at.$name')));

  static Object? _spied(Object? value, String at) => switch (value) {
    final Json json => Spy(json, at),
    final List<Object?> list => [for (final (place, one) in list.indexed) _spied(one, '$at[$place]')],
    _ => value,
  };

  @override
  Object? operator [](Object? key) {
    if (key is String) _read.add(key);
    return _inside[key];
  }

  @override
  Iterable<String> get keys => _json.keys;

  /// Every field nothing read, by where it is.
  List<String> get unread => [
    for (final MapEntry(:key, :value) in _inside.entries)
      if (!_read.contains(key)) '$_at.$key' else ..._unread(value),
  ];

  static List<String> _unread(Object? value) => switch (value) {
    final Spy spy => spy.unread,
    final List<Object?> list => [for (final one in list) ..._unread(one)],
    _ => const [],
  };

  @override
  void operator []=(String key, Object? value) => throw UnsupportedError('read only');
  @override
  void clear() => throw UnsupportedError('read only');
  @override
  Object? remove(Object? key) => throw UnsupportedError('read only');
}
