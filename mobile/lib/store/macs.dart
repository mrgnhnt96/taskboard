import 'package:flutter/foundation.dart';

import '../api/mac_error.dart';
import '../connect/mac_link.dart';
import '../sign/keys.dart';
import 'mac_store.dart';
import 'saved_mac.dart';
import 'world.dart';

/// The Macs this phone is connected to, side by side. Each has its own keys, connection and content, so nothing one of
/// them says can touch another's. It tells its listeners when anything of any of them changes.
class Macs extends ChangeNotifier {
  Macs(this.world) {
    unlock();
  }

  static const _file = 'macs.json';

  final World world;
  var _all = <MacStore>[];
  var _isLocked = true;
  var _isInForeground = false;

  List<MacStore> get all => List.unmodifiable(_all);

  /// The list is there but can't be read yet: a notification started the app while the phone was locked.
  bool get isLocked => _isLocked;

  /// Reads the list, if it couldn't be read before.
  void unlock() {
    if (!_isLocked) return;
    final data = world.records.read(_file);
    if (data == null && world.records.has(_file)) return;
    _isLocked = false;
    _all = [for (final record in data == null ? const <SavedMac>[] : SavedMac.decode(data)) _store(record)];
    if (_isInForeground) _open();
    notifyListeners();
  }

  /// Everything that waits on the owner, for the badge. Null while a Mac hasn't said how much that is.
  int? get needs {
    if (_isLocked) return null;
    var sum = 0;
    for (final store in _all) {
      if (store.state is Unpaired) continue;
      final needs = store.mac?.needs;
      if (needs == null) return null;
      sum += needs;
    }
    return sum;
  }

  MacStore? operator [](String id) {
    for (final store in _all) {
      if (store.id == id) return store;
    }
    return null;
  }

  /// Opens a stream to every Mac.
  void foreground() {
    _isInForeground = true;
    _isLocked ? unlock() : _open();
  }

  void _open() {
    for (final store in _all) {
      store.foreground().ignore();
    }
  }

  /// Closes the streams. What waits on the owner then comes as notifications.
  void background() {
    _isInForeground = false;
    for (final store in _all) {
      store.background();
    }
  }

  /// Keeps a Mac that was just paired. One that was here before starts over with its new keys. Throws
  /// [Trouble.locked] when they can't be kept now.
  Future<MacStore> add(SavedMac record, KeyPair keys) async {
    unlock();
    if (_isLocked) throw Trouble.locked;
    try {
      await world.keys.keep(keys, record.id);
    } on KeyError {
      throw Trouble.locked;
    }
    keys.release();
    final new_ = _store(record);
    final place = _all.indexWhere((store) => store.id == record.id);
    if (place < 0) {
      _all.add(new_);
    } else {
      _close(_all[place]);
      _all[place] = new_;
    }
    _write();
    if (_isInForeground) new_.foreground().ignore();
    notifyListeners();
    return new_;
  }

  /// Drops everything this phone has of a Mac. Tell the Mac first with `Act.leave`, when it can be reached.
  Future<void> forget(String id) async {
    final store = this[id];
    if (store == null) return;
    _all.remove(store);
    _close(store);
    store.saved.clear();
    _write();
    notifyListeners();
    await world.keys.forget(id);
  }

  void _close(MacStore store) {
    store
      ..background()
      ..dispose();
  }

  @override
  void dispose() {
    _all.forEach(_close);
    super.dispose();
  }

  MacStore _store(SavedMac record) =>
      MacStore(record, world: world, onRecord: _write)..addListener(notifyListeners);

  void _write() => world.records.write(_file, SavedMac.encode([for (final store in _all) store.record]));
}
