import 'dart:async';
import 'dart:convert';

import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/call.dart';
import '../api/mac_client.dart';
import '../api/mac_error.dart';
import '../api/read.dart';
import '../connect/mac_link.dart';
import '../connect/pace.dart';
import '../connect/turn.dart';
import '../connect/wire.dart';
import '../models/mac.dart';
import '../models/mac_event.dart';
import '../sign/keys.dart';
import 'files.dart';
import 'mac_face.dart';
import 'saved_copy.dart';
import 'saved_mac.dart';
import 'shown.dart';
import 'world.dart';

/// Everything the app knows of one Mac: how it's connected, what's shown of it, and what was last shown.
class MacStore extends ChangeNotifier {
  /// `onRecord` is told when the record should be written again.
  MacStore(this._record, {required this._world, required this._onRecord})
    : saved = SavedCopy(_record.id, _world.copies) {
    if (saved.read(Read.mac.target) case final body?) {
      try {
        _mac = Read.mac.value(body);
      } on MacError {
        // An older version of the app may have saved it.
      }
    }
  }

  final World _world;
  final void Function() _onRecord;
  final SavedCopy saved;
  final _shown = <Shown>[];

  SavedMac _record;
  Mac? _mac;
  MacLink? _link;
  KeyPair? _keys;
  Future<MacLink>? _making;
  var _isInForeground = false;
  var _isGone = false;

  String get id => _record.id;

  /// The owner's nickname for it, or else its own name.
  String get name => _record.nickname ?? ownName;
  String get ownName => _mac?.name ?? _record.name;
  MacPicture? get picture => _record.picture;
  SavedMac get record => _record;

  /// Names it on this phone and gives it a picture. Null takes either away.
  void setFace(String? nickname, MacPicture? picture) {
    _write(_record.withFace(nickname, picture));
    notifyListeners();
  }

  /// What the Mac last said of itself, for its card.
  Mac? get mac => _mac;

  /// [Unpaired] when the Mac removed this phone, or its keys are gone.
  LinkState get state => _record.removed ? const Unpaired() : _link?.state ?? const Off();

  /// Why it can't be reached, also while it's being tried again.
  WhyNot? get lastReason => _link?.lastReason;
  bool get isConnected => _link?.isConnected ?? false;

  /// Has the attached file that's shown now.
  Files get opened => _world.opened;
  Pace get pace => _world.pace;

  // Foreground and background

  Future<void> foreground() async {
    _isInForeground = true;
    try {
      final link = await _connection();
      if (_isInForeground && link == _link) link.start();
    } on MacError {
      // Keys that can't be read now, as while the phone is locked, are tried again next time.
    }
  }

  void background() {
    _isInForeground = false;
    _link?.stop();
    for (final one in _shown) {
      one.save();
    }
    saved.prune();
  }

  void tryNow() => _link?.tryNow();

  /// Made when it's first needed. An action uses it without opening the stream.
  Future<MacLink> _connection() async {
    if (_record.removed || _isGone) throw Trouble.pairAgain;
    return _link ?? await (_making ??= _connect().whenComplete(() => _making = null));
  }

  Future<MacLink> _connect() async {
    final KeyPair? keys;
    try {
      keys = await _world.keys.load(id);
    } on KeyError {
      throw Trouble.locked;
    }
    if (keys == null) await _removed();
    if (keys == null || _isGone) {
      keys?.release();
      throw Trouble.pairAgain;
    }
    _keys = keys;
    return _link =
        MacLink(
            client: MacClient(mac: id, phone: _record.phone.id, keys: keys, wire: _world.wire(_record.cert)),
            cert: _record.cert,
            addresses: _record.addresses,
            surroundings: _world.surroundings,
            pace: pace,
          )
          ..onEvent = _take
          ..onAddresses = ((addresses) => _write(_record.copyWith(addresses: addresses)))
          ..onLost = (() => _write(_record.copyWith(heard: clock.now())))
          ..addListener(notifyListeners);
  }

  void _write(SavedMac record) {
    _record = record;
    _onRecord();
  }

  void _disconnect() {
    _link?.dispose();
    _link = null;
    _keys?.release();
    _keys = null;
  }

  Future<void> _removed() async {
    if (_record.removed || _isGone) return;
    _disconnect();
    saved.clear();
    _mac = null;
    _write(_record.copyWith(removed: true));
    notifyListeners();
    await _world.keys.forget(id);
  }

  @override
  void dispose() {
    _isGone = true;
    _disconnect();
    super.dispose();
  }

  // Asking. These throw a [MacError].

  /// Stopped by `until`, it's `lost`.
  Future<Answer> send(Call call, {FacePrompt? face, Turn? until}) async =>
      (await _connection()).send(call, face: face, until: until);

  Future<T> read<T>(Read<T> read) async => read.value((await send(read.call)).body);

  /// Does it now or fails. It's never kept to send later; after `lost`, the same act can be performed again.
  Future<T> perform<T>(Act<T> act, {FacePrompt? face, Turn? until}) async =>
      act.value((await send(act.call, face: face, until: until)).body);

  /// Asks for the owner's face now, for what's performed with it later.
  Future<void> unlock(FacePrompt face) async => (await _connection()).unlock(face);

  /// Asks the Mac how it is, for when there's no stream to say so.
  Future<void> look() async {
    try {
      _learn(await read(Read.mac));
    } on MacError {
      // What was last known stays.
    }
  }

  // Events

  /// Keeps it up to date until it's dropped.
  void show(Shown one) {
    _shown.add(one);
    // Not before its maker is done with it.
    scheduleMicrotask(one.catchUp);
  }

  void drop(Shown one) => _shown.remove(one);

  /// Reads everything of a kind again that's on a page now.
  Future<void> refresh<T extends Shown>() => Future.wait([for (final one in _shown.whereType<T>()) one.refresh()]);

  void _take(MacEvent event) {
    switch (event) {
      case Hello(:final mac) || MacChanged(:final mac):
        _learn(mac);
      case Removed():
        unawaited(_removed());
        return;
      case Reset():
        saved.clear();
      default:
    }
    for (final one in [..._shown]) {
      if (!one.isGone) one.take(event);
      if (event is Hello) one.catchUp();
    }
  }

  void _learn(Mac mac) {
    if (_isGone || _record.removed) return;
    _mac = mac;
    saved.write(Read.mac.target, utf8.encode(jsonEncode(mac.json)));
    _write(_record.copyWith(name: mac.name, heard: clock.now()));
    notifyListeners();
  }
}
