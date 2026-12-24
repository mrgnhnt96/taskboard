import 'dart:typed_data';

/// Where a picture or file comes from.
enum PickFrom { paste, photos, camera, files }

/// What was copied, when it's something that can be attached.
enum Copied { picture, file }

enum PickTrouble {
  /// The owner doesn't let the app use the camera.
  cameraOff,
  noCamera,

  /// iOS gave something that couldn't be read or kept.
  unreadable,

  /// There's no room for all of them.
  tooMany,
}

/// One that was picked. Its bytes are among the drafts already, at `Attached.folder` under its `id`.
typedef Picked = ({
  String id,

  /// Null for one that has no name of its own, as a photo.
  String? name,

  /// What a name ends with, without the dot.
  String ending,
  int bytes,
  String sha256,
  bool isPicture,
});

/// One that was left where it is.
typedef TooBig = ({String? name, int bytes});

class Picks {
  const Picks(this.all, {this.tooBig = const [], this.trouble});

  /// Empty when the owner changed their mind.
  final List<Picked> all;
  final List<TooBig> tooBig;
  final PickTrouble? trouble;
}

/// Has iOS ask the owner for pictures and files.
abstract interface class Picker {
  /// Looks at what kind of thing was copied, without reading it: iOS tells the owner when an app reads it.
  Future<Copied?> copied();

  /// Pictures come as JPEG, PNG or GIF, whatever the phone keeps them as.
  Future<Picks> pick(PickFrom from, {required int atMost, required int limit});

  /// One photo that the owner cut to a square, as a small JPEG. Null when they changed their mind.
  Future<Uint8List?> square();

  /// One emoji, from iOS's keyboard. Null when the owner changed their mind, or [closeEmoji] put the keyboard away.
  Future<String?> emoji();
  void closeEmoji();
}
