import 'package:flutter/services.dart';

import '../compose/picker.dart';
import '../models/json.dart';

/// iOS's own pickers, camera and clipboard: `ios/Runner/PickChannel.swift`.
class PhonePicker implements Picker {
  const PhonePicker();

  static const _channel = MethodChannel('com.mrgnhnt.taskboard/pick');

  @override
  Future<Copied?> copied() async {
    try {
      return Copied.values.asNameMap()[await _channel.invokeMethod<String>('copied')];
    } on PlatformException {
      return null;
    }
  }

  @override
  Future<Picks> pick(PickFrom from, {required int atMost, required int limit}) async {
    try {
      final got = await _channel.invokeMapMethod<String, Object?>('pick', {
        'from': from.name,
        'at_most': atMost,
        'limit': limit,
      });
      Iterable<Json> list(String name) => [for (final one in got?[name] as List? ?? const []) (one as Map).cast()];
      return Picks(
        [
          for (final one in list('all'))
            (
              id: one['id']! as String,
              name: one['name'] as String?,
              ending: one['ending']! as String,
              bytes: one['bytes']! as int,
              sha256: one['sha256']! as String,
              isPicture: one['picture']! as bool,
            ),
        ],
        tooBig: [for (final one in list('too_big')) (name: one['name'] as String?, bytes: one['bytes']! as int)],
        trouble: PickTrouble.values.asNameMap()[got?['trouble']],
      );
    } on PlatformException {
      return const Picks([], trouble: PickTrouble.unreadable);
    }
  }

  @override
  Future<Uint8List?> square() => _one('square');

  @override
  Future<String?> emoji() => _one('emoji');

  /// One that can't be read is as good as none.
  Future<T?> _one<T>(String method) async {
    try {
      return await _channel.invokeMethod<T>(method);
    } on PlatformException {
      return null;
    }
  }

  @override
  void closeEmoji() => _channel.invokeMethod<void>('emoji_done').ignore();
}
