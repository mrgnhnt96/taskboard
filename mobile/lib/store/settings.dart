import 'dart:convert';

import 'files.dart';

/// What the owner settled in this app, that no Mac knows of.
class Settings {
  Settings(this._files);

  static const _file = 'settings.json';

  final Files _files;
  Map<String, Object?>? _read;

  Map<String, Object?> get _all {
    if (_read case final all?) return all;
    final data = _files.read(_file);
    // It can't be read while the phone is locked: ask again next time.
    if (data == null) return _files.has(_file) ? {} : _read = {};
    try {
      return _read = jsonDecode(utf8.decode(data)) as Map<String, Object?>;
    } on Object {
      return _read = {};
    }
  }

  Object? operator [](String name) => _all[name];

  void operator []=(String name, Object? value) {
    _all[name] = value;
    if (_read case final all?) _files.write(_file, utf8.encode(jsonEncode(all)));
  }
}
