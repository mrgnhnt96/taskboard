import 'dart:typed_data';

/// A key's public half, and where its private half is.
class PublicKey {
  const PublicKey({required this.type, required this.point});

  /// `secure_enclave`, or `software` in a debug build on a simulator.
  final String type;

  /// The uncompressed point, base64url.
  final String point;
}

/// This phone's two keys for one Mac. Their private halves never get to Dart.
abstract interface class KeyPair {
  /// Signs every request.
  PublicKey get request;

  /// Signs what starts work or cuts a release, behind Face ID.
  PublicKey get face;

  /// Asks for a face. `reason` says what the owner is about to do.
  Future<FaceCheck> unlock(String reason);

  /// The 64 bytes `r || s`, by the Face ID key when there's a check that passed.
  Future<Uint8List> sign(Uint8List data, {FaceCheck? face});

  /// Lets go of the keys. Those kept for a Mac stay kept.
  void release();
}

/// A Face ID prompt that passed. What's signed with it doesn't ask again, until it's done.
abstract interface class FaceCheck {
  void done();
}

/// Makes this phone's keys, and keeps a pair for each Mac.
abstract interface class KeyStore {
  /// A new pair, not kept yet: a Mac that turns this phone down leaves the pair it already had alone.
  Future<KeyPair> make();
  Future<void> keep(KeyPair keys, String mac);
  Future<KeyPair?> load(String mac);
  Future<void> forget(String mac);
}

enum KeyError implements Exception {
  notMade,

  /// The keychain said no, as it does while the phone is locked.
  keychain,

  /// The owner closed the Face ID prompt, or it didn't know them.
  cancelled,

  /// The faces enrolled on the phone changed, which destroys the key: this Mac has to be paired again.
  facesChanged,

  /// Face ID is locked, or the owner doesn't let the app use it.
  faceUnavailable,
}

/// One Face ID prompt for a request that may have to be sent more than once. It's shown the first time it's needed.
class FacePrompt {
  FacePrompt(this.reason);

  /// What the owner is about to do.
  final String reason;
  FaceCheck? _passed;

  Future<FaceCheck> pass(KeyPair keys) async => _passed ??= await keys.unlock(reason);

  void done() {
    _passed?.done();
    _passed = null;
  }
}
