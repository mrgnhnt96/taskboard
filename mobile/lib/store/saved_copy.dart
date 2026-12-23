import 'dart:convert';

import '../sign/coding.dart';
import 'files.dart';

/// What was last shown of one Mac, so it opens at once and can be read while the Mac can't be reached.
class SavedCopy {
  const SavedCopy(this._mac, this._files);

  /// Pages kept for each Mac. The ones not written for the longest go first.
  static const _most = 300;

  final String _mac;
  final Files _files;

  List<int>? read(String target) => _files.read(_name(target));
  void write(String target, List<int> data) => _files.write(_name(target), data);
  void delete(String target) => _files.delete(_name(target));
  void clear() => _files.delete(_mac);
  void prune() => _files.names(_mac).skip(_most).forEach(_files.delete);

  String _name(String target) => '$_mac/${digest(utf8.encode(target))}';
}
