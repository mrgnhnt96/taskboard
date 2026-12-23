import 'dart:typed_data';

import '../models/json.dart';
import '../sign/coding.dart';
import '../sign/keys.dart';
import 'fixtures.dart';
import 'p256.dart';

/// The fixtures' own keys. They guard nothing.
class StandInKeys implements KeyStore {
  StandInKeys(Fixtures fixtures, {String type = 'software'})
    : pair = StandInPair(key(fixtures, 'request', type), key(fixtures, 'face', type));

  static StandInKey key(Fixtures fixtures, String name, [String type = 'software']) {
    final key = (fixtures.object('signing')['keys']! as Json)[name]! as Json;
    return StandInKey(
      PublicKey(type: type, point: key['public']! as String),
      fromBase64url(key['private']! as String)!,
    );
  }

  final StandInPair pair;

  @override
  Future<KeyPair> make() async => pair;
  @override
  Future<void> keep(KeyPair keys, String mac) async {}
  @override
  Future<KeyPair?> load(String mac) async => pair;
  @override
  Future<void> forget(String mac) async {}
}

class StandInKey {
  const StandInKey(this.public, this.private);

  final PublicKey public;
  final Uint8List private;
}

class StandInPair implements KeyPair {
  StandInPair(this._request, this._face);

  final StandInKey _request;
  final StandInKey _face;

  /// Every Face ID prompt so far.
  final prompts = <String>[];

  /// What the next prompt says instead of yes.
  KeyError? refuses;

  /// Prompts that passed and aren't done yet.
  int open = 0;
  bool isReleased = false;

  @override
  PublicKey get request => _request.public;
  @override
  PublicKey get face => _face.public;

  @override
  Future<FaceCheck> unlock(String reason) async {
    prompts.add(reason);
    if (refuses case final error?) throw error;
    open++;
    return _Check(this);
  }

  @override
  Future<Uint8List> sign(Uint8List data, {FaceCheck? face}) async =>
      P256.sign((face == null ? _request : _face).private, data);

  @override
  void release() => isReleased = true;
}

class _Check implements FaceCheck {
  _Check(this._pair);

  final StandInPair _pair;

  @override
  void done() => _pair.open--;
}
