import 'dart:convert';
import 'dart:typed_data';

import '../compose/attached.dart';
import '../compose/picker.dart';
import '../sign/coding.dart';
import '../store/files.dart';

/// Picks the same things each time, or whatever a test says, without asking.
class StandInPicker implements Picker {
  StandInPicker({this.has, this.cameraIsOff = false});

  /// Where the drafts are. The stand-in world sets it.
  late Files folder;

  /// What was copied.
  Copied? has;
  bool cameraIsOff;

  /// What's picked next, in place of the usual.
  final next = <PickFrom, Picks>{};

  /// Where things were asked for.
  final asked = <PickFrom>[];
  var _count = 0;

  /// A picture of one colour, as a PNG.
  static final picture = base64Decode(
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
  );

  /// Keeps bytes among the drafts, as the real one does.
  Picked keep(Uint8List data, {String? name, String ending = 'png', bool isPicture = true}) {
    final id = 'picked-${++_count}-${DateTime.now().microsecondsSinceEpoch}';
    folder.write('${Attached.folder}/$id', data);
    return (id: id, name: name, ending: ending, bytes: data.length, sha256: digest(data), isPicture: isPicture);
  }

  Picked file(String name, {int bytes = 2200000}) =>
      keep(Uint8List(bytes), name: name, ending: name.split('.').last, isPicture: false);

  @override
  Future<Copied?> copied() async => has;

  @override
  Future<Picks> pick(PickFrom from, {required int atMost, required int limit}) async {
    asked.add(from);
    if (next.remove(from) case final picks?) return picks;
    return switch (from) {
      PickFrom.camera when cameraIsOff => const Picks([], trouble: PickTrouble.cameraOff),
      PickFrom.files => Picks([file('Speaker plan.pdf')]),
      PickFrom.paste when has == null => const Picks([]),
      PickFrom.paste when has == Copied.file => Picks([file('Speaker plan.pdf')]),
      PickFrom.photos => Picks([for (var i = 0; i < 2 && i < atMost; i++) keep(picture)]),
      _ => Picks([keep(picture)]),
    };
  }

  /// The emoji that's picked next.
  String? nextEmoji = '🦊';

  @override
  Future<Uint8List?> square() async => picture;

  @override
  Future<String?> emoji() async => nextEmoji;

  @override
  void closeEmoji() {}
}
