import 'dart:math';

import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../connect/turn.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'attached.dart';
import 'drafts.dart';
import 'picker.dart';

/// Something about the pictures and files, said under them.
sealed class AttachNote {
  const AttachNote();
}

/// The last one taken off. It can come back.
class TookOff extends AttachNote {
  const TookOff(this.one);

  final Attached one;
}

class TooBigNote extends AttachNote {
  const TooBigNote(this.all, this.from);

  final List<TooBig> all;
  final PickFrom from;
}

/// There's no room for another.
class FullNote extends AttachNote {
  const FullNote();
}

class PickNote extends AttachNote {
  const PickNote(this.trouble);

  final PickTrouble trouble;
}

/// The owner stopped it while the pictures and files were going.
class Stopped implements Exception {
  const Stopped();
}

/// The pictures and files can't go along.
class CannotGo implements Exception {
  const CannotGo(this.why);

  /// The phone doesn't have the bytes any more.
  CannotGo.unread(Attached one) : why = '${one.said} can’t be read. Remove it and attach it again.';

  CannotGo.tooOld(MacStore mac) : why = 'Taskboard on ${mac.name} is too old for pictures and files.';

  final String why;
}

/// One on its way to a Mac. The same `id` can't get there twice.
class _Upload {
  final id = Act.newId();

  /// The number that what it goes with names it by, once it's there.
  int? file;
}

/// The pictures and files of something that's being written: picking them, taking them off, and getting them to a Mac
/// before what names them.
mixin Attaching on ChangeNotifier {
  Copied? _copied;
  var _isAttaching = false;
  AttachNote? _attachNote;

  /// Those taken off and where each was, the last one last.
  final _tookOff = <(int, Attached)>[];

  /// What got to a Mac for something that hasn't, by the Mac and the picture or file.
  final _uploads = <(String, String), _Upload>{};

  /// Ends when the owner stops the pictures and files that are going.
  Turn? _going;
  int? _sendingAt;

  List<Attached> get attached;

  @protected
  set attached(List<Attached> all);

  @protected
  Drafts get drafts;

  @protected
  Picker get picker;

  /// It's on its way, so nothing of it changes.
  bool get isSending;

  /// Nobody is writing it any more.
  @protected
  bool get isClosed;

  @protected
  MacStore? macAt(String id);

  @protected
  void changed();

  /// Its Mac takes them.
  bool get canAttach;

  /// What was copied that can be attached, when it was last looked at.
  Copied? get copied => _copied;

  /// What was picked is still being read.
  bool get isAttaching => _isAttaching;
  AttachNote? get attachNote =>
      _attachNote ??
      switch (_tookOff.lastOrNull) {
        (_, final one) => TookOff(one),
        null => null,
      };

  /// Those whose bytes are still wanted: the ones that were taken off can come back.
  Iterable<Attached> get wanted => [...attached, for (final (_, one) in _tookOff) one];

  /// The Mac that has it already.
  MacStore? macOf(Attached one) => switch (one.there) {
    (:final mac, one: _) => macAt(mac),
    null => null,
  };

  String pathOf(Attached one) => drafts.pathOf(one);

  Uint8List? read(Attached one) => drafts.read(one);

  Future<void> lookAtCopied() async {
    final copied = await picker.copied();
    if (copied == _copied) return;
    _copied = copied;
    changed();
  }

  /// Whether another fits. It's said when it doesn't.
  bool checkRoom() {
    if (attached.length < Attached.most) return true;
    _attachNote = const FullNote();
    Haptic.refused.play();
    changed();
    return false;
  }

  /// Tells how many came.
  Future<int> attach(PickFrom from) async {
    if (_isAttaching || isSending) return 0;
    if (!checkRoom()) return 0;
    final room = Attached.most - attached.length;
    _attachNote = null;
    _isAttaching = true;
    changed();
    final Picks(:all, :tooBig, :trouble) = await picker.pick(from, atMost: room, limit: Attached.limit);
    _isAttaching = false;
    // It was closed while they were being read.
    if (isClosed) {
      drafts.sweep();
      return 0;
    }
    final now = [...attached];
    for (final one in all.take(room)) {
      now.add(Attached.picked(one, from, [...now, for (final (_, gone) in _tookOff) gone]));
    }
    if (all.isNotEmpty) {
      _tookOff.clear();
      attached = now;
      Haptic.sent.play();
    }
    _attachNote = tooBig.isNotEmpty
        ? TooBigNote(tooBig, from)
        : trouble == PickTrouble.tooMany
        ? const FullNote()
        : trouble != null
        ? PickNote(trouble)
        : null;
    if (_attachNote != null) Haptic.refused.play();
    changed();
    return all.length;
  }

  void takeOff(Attached one) {
    final place = attached.indexWhere((other) => other.id == one.id);
    if (place < 0 || isSending) return;
    _tookOff.add((place, one));
    _attachNote = null;
    attached = [...attached]..removeAt(place);
    Haptic.choose.play();
    changed();
  }

  /// Brings back the last one taken off.
  void putBack() {
    if (_tookOff.isEmpty || isSending) return;
    final (place, one) = _tookOff.removeLast();
    attached = [...attached]..insert(min(place, attached.length), one);
    Haptic.choose.play();
    changed();
  }

  @protected
  void forgetAttachNote() => _attachNote = null;

  /// Those that were taken off can't come back now.
  @protected
  void forgetTakenOff() => _tookOff.clear();

  /// Which picture or file is on its way.
  int? get sendingAt => _sendingAt;

  /// The pictures and files are going, which can be stopped.
  bool get isUploading => _sendingAt != null;

  /// Stops the pictures and files that are going. Nothing of it stays on the Mac.
  void stopSending() {
    final going = _going;
    if (going == null) return;
    _going = null;
    _sendingAt = null;
    didStop();
    going.end();
    takeBack();
    changed();
  }

  /// The pictures and files that were going won't get there.
  @protected
  void didStop() {}

  /// Drops what's on a Mac for something that didn't get there.
  @protected
  void takeBack() {
    for (final (mac, one) in [..._uploads.keys]) {
      _drop(mac, one);
    }
  }

  /// Drops one that's on a Mac and won't go along.
  @protected
  void takeBackOne(Attached one) {
    for (final (mac, id) in [..._uploads.keys]) {
      if (id == one.id) _drop(mac, id);
    }
  }

  void _drop(String mac, String one) {
    if (_uploads.remove((mac, one))?.file case final file?) macAt(mac)?.perform(Act.dropFile(file)).ignore();
  }

  /// What they went with has them, or their Mac let go of them.
  @protected
  void forgetUploads() => _uploads.clear();

  /// Sends the pictures and files one by one, but for those that are there already.
  @protected
  Future<List<int>> upload(MacStore mac, List<Attached> all) async {
    final turn = _going = Turn(), files = <int>[];
    try {
      for (final (place, one) in all.indexed) {
        if (one.there != null) continue;
        final upload = _uploads[(mac.id, one.id)] ??= _Upload();
        if (upload.file case final file?) {
          files.add(file);
          continue;
        }
        _sendingAt = place;
        changed();
        final bytes = drafts.read(one);
        if (bytes == null) throw CannotGo.unread(one);
        final action = Act.sendFile(one.name, bytes, sha256: one.sha256, id: upload.id);
        final file = await mac.perform(action, until: turn);
        if (turn.isOver) {
          mac.perform(Act.dropFile(file)).ignore();
          throw const Stopped();
        }
        files.add(upload.file = file);
      }
      return files;
    } on MacError {
      if (turn.isOver) throw const Stopped();
      rethrow;
    } finally {
      if (identical(_going, turn)) {
        _going = null;
        _sendingAt = null;
        changed();
      }
    }
  }
}
