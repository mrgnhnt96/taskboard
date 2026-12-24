import 'dart:io';
import 'dart:typed_data';

/// One of the app's folders. The Swift side makes them: none goes into backups, and only the one shared with the
/// notification extension can be read while the phone is locked. What's written here takes that over from its folder.
class Files {
  const Files(this._folder);

  final Directory _folder;

  File _file(String name) => File('${_folder.path}/$name');

  String path(String name) => _file(name).path;

  /// Whether a file is there, even while it can't be read.
  bool has(String name) => _file(name).existsSync();

  Uint8List? read(String name) {
    try {
      return _file(name).readAsBytesSync();
    } on FileSystemException {
      return null;
    }
  }

  /// All of it or nothing: a file is never half written.
  void write(String name, List<int> data) {
    final file = _file(name);
    final draft = File('${file.path}.new');
    try {
      file.parent.createSync(recursive: true);
      draft
        ..writeAsBytesSync(data, flush: true)
        ..renameSync(file.path);
    } on FileSystemException {
      if (draft.existsSync()) draft.deleteSync();
    }
  }

  /// A file, or a folder with what's in it.
  void delete(String name) {
    try {
      _file(name).deleteSync(recursive: true);
    } on FileSystemException {
      // It wasn't there.
    }
  }

  /// The names in a folder, last written first.
  List<String> names(String folder) {
    try {
      final dated = [
        for (final file in Directory('${_folder.path}/$folder').listSync())
          (name: '$folder/${file.uri.pathSegments.last}', written: file.statSync().modified),
      ]..sort((one, other) => other.written.compareTo(one.written));
      return [for (final file in dated) file.name];
    } on FileSystemException {
      return const [];
    }
  }
}
