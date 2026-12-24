import 'dart:convert';
import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import 'coding.dart';
import 'keys.dart';

/// What makes each signature different: the time in milliseconds and 16 random bytes.
class Stamp {
  const Stamp(this.time, this.nonce);

  /// `ahead` is how far the Mac's clock is ahead of this phone's, in milliseconds.
  factory Stamp.now({int ahead = 0}) => Stamp(
    DateTime.now().millisecondsSinceEpoch + ahead,
    base64url([for (var i = 0; i < 16; i++) _random.nextInt(256)]),
  );

  static final _random = Random.secure();

  final int time;
  final String nonce;
}

/// Signs requests to one Mac, as docs/PHONE-API.md's "Signing" says.
class Signer {
  const Signer({required this.mac, required this.phone, required this.keys});

  static const api = 1;

  /// The phone id a request to pair is signed with.
  static const pairing = 'pair';

  final String mac;
  final String phone;
  final KeyPair keys;

  /// The signing headers. A `face` that passed adds the Face ID key's signature.
  Future<Map<String, String>> headers({
    required String method,
    required String target,
    required Uint8List? body,
    String? sha256,
    required Stamp stamp,
    FaceCheck? face,
  }) async {
    Uint8List signed(bool face) =>
        utf8.encode(lines(method: method, target: target, body: body, sha256: sha256, stamp: stamp, face: face));
    return {
      'X-Phone-Api': '$api',
      'X-Phone-Id': phone,
      'X-Phone-Time': '${stamp.time}',
      'X-Phone-Nonce': stamp.nonce,
      'X-Phone-Signature': base64url(await keys.sign(signed(false))),
      if (face != null) 'X-Phone-Face-Signature': base64url(await keys.sign(signed(true), face: face)),
    };
  }

  /// The eight lines a key signs. `target` is the path and query exactly as sent. A big body comes with its `sha256`, so
  /// it isn't worked out again.
  String lines({
    required String method,
    required String target,
    required Uint8List? body,
    String? sha256,
    required Stamp stamp,
    bool face = false,
  }) => [
    face ? 'taskboard-phone-face-v1' : 'taskboard-phone-v1',
    mac,
    phone,
    method,
    target,
    sha256 ?? digest(body ?? const []),
    '${stamp.time}',
    stamp.nonce,
  ].join('\n');
}

/// The six digits both screens show while pairing.
String checkNumber({required String code, required String request, required String face}) {
  final bytes = sha256.convert(utf8.encode('taskboard-pair-check-v1\n$code\n$request\n$face')).bytes;
  final number = bytes.take(4).fold(0, (all, byte) => all << 8 | byte);
  return '${number % 1000000}'.padLeft(6, '0');
}
