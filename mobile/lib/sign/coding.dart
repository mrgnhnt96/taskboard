import 'dart:convert';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

/// Base64url without padding, the only kind the phone API uses.
String base64url(List<int> bytes) => base64Url.encode(bytes).replaceAll('=', '');

final _base64url = RegExp(r'^[A-Za-z0-9_-]*$');

/// Null when it isn't base64url without padding.
Uint8List? fromBase64url(String text) {
  if (!_base64url.hasMatch(text)) return null;
  try {
    return base64Url.decode(text.padRight((text.length + 3) ~/ 4 * 4, '='));
  } on FormatException {
    return null;
  }
}

/// The SHA-256 of some bytes, in lowercase hex.
String digest(List<int> bytes) => sha256.convert(bytes).toString();

/// The SHA-256 of a certificate's DER bytes, base64url.
String fingerprint(List<int> der) => base64url(sha256.convert(der).bytes);
