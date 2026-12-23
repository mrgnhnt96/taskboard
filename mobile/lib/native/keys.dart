import 'package:flutter/services.dart';

import '../sign/keys.dart';

/// The phone's own keys: `ios/Taskboard/Sign/Keys.swift`, by way of `ios/Runner/KeysChannel.swift`.
class PhoneKeys implements KeyStore {
  const PhoneKeys();

  static const _channel = MethodChannel('com.mrgnhnt.taskboard/keys');

  @override
  Future<KeyPair> make() async => _PhoneKeyPair((await _ask<Map<Object?, Object?>>('make'))!);

  @override
  Future<KeyPair?> load(String mac) async {
    final found = await _ask<Map<Object?, Object?>>('load', {'mac': mac});
    return found == null ? null : _PhoneKeyPair(found);
  }

  @override
  Future<void> keep(KeyPair keys, String mac) =>
      _ask<void>('keep', {'keys': (keys as _PhoneKeyPair).number, 'mac': mac});

  @override
  Future<void> forget(String mac) => _ask<void>('forget', {'mac': mac});

  static Future<T?> _ask<T>(String method, [Map<String, Object?>? asked]) async {
    try {
      return await _channel.invokeMethod<T>(method, asked);
    } on PlatformException catch (error) {
      throw switch (error.code) {
        'keychain' => KeyError.keychain,
        'cancelled' => KeyError.cancelled,
        'faces_changed' => KeyError.facesChanged,
        'face_unavailable' => KeyError.faceUnavailable,
        _ => KeyError.notMade,
      };
    }
  }
}

class _PhoneKeyPair implements KeyPair {
  _PhoneKeyPair(Map<Object?, Object?> made)
    : number = made['keys']! as int,
      request = _public(made['request']),
      face = _public(made['face']);

  /// What Swift knows the pair by.
  final int number;

  @override
  final PublicKey request;

  @override
  final PublicKey face;

  static PublicKey _public(Object? key) {
    final parts = key! as Map<Object?, Object?>;
    return PublicKey(type: parts['type']! as String, point: parts['public']! as String);
  }

  @override
  Future<FaceCheck> unlock(String reason) async =>
      _PassedCheck((await PhoneKeys._ask<int>('unlock', {'keys': number, 'reason': reason}))!);

  @override
  Future<Uint8List> sign(Uint8List data, {FaceCheck? face}) async => (await PhoneKeys._ask<Uint8List>('sign', {
    'keys': number,
    'data': data,
    if (face != null) 'check': (face as _PassedCheck).number,
  }))!;

  @override
  void release() => PhoneKeys._ask<void>('release', {'keys': number}).ignore();
}

class _PassedCheck implements FaceCheck {
  _PassedCheck(this.number);

  final int number;

  @override
  void done() => PhoneKeys._ask<void>('release', {'check': number}).ignore();
}
