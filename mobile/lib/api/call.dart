import 'dart:convert';
import 'dart:typed_data';

/// One request, before it's signed.
class Call {
  const Call({
    this.method = 'GET',
    required this.target,
    this.body,
    this.sha256,
    this.face = false,
    this.reason = allow,
    this.headers = const {},
    this.timeout = const Duration(seconds: 30),
  });

  final String method;

  /// The path and query, exactly as sent and signed.
  final String target;
  final Uint8List? body;

  /// The body's, in lowercase hex, when it's known already.
  final String? sha256;

  /// It needs the Face ID key's signature too.
  final bool face;

  /// What the Face ID prompt says it's for.
  final String reason;
  final Map<String, String> headers;

  /// How long nothing may move before it counts as lost.
  final Duration timeout;

  /// What the Face ID prompt says when nothing better is known.
  static const allow = 'Allow this on your Mac';

  static const base = '/tasks/api';

  /// Joins path pieces, each escaped by itself.
  static String path(List<String> pieces) => base + pieces.map((piece) => '/${_escape(piece)}').join();

  /// Routes take a goal, task or backlog item by its number: `12` for `T12`.
  static String number(String ref) => ref.replaceFirst(RegExp('^[A-Za-z]+'), '');

  /// Leaves out what's null.
  static String query(String path, Map<String, String?> items) {
    final query = [
      for (final MapEntry(:key, :value) in items.entries)
        if (value != null) '$key=${_escape(value, keepColon: true)}',
    ].join('&');
    return query.isEmpty ? path : '$path?$query';
  }

  static String _escape(String text, {bool keepColon = false}) {
    final escaped = StringBuffer();
    for (final byte in utf8.encode(text)) {
      final character = String.fromCharCode(byte);
      final isPlain = _plain.hasMatch(character) || keepColon && character == ':';
      escaped.write(isPlain ? character : '%${byte.toRadixString(16).toUpperCase().padLeft(2, '0')}');
    }
    return '$escaped';
  }

  static final _plain = RegExp(r'^[A-Za-z0-9\-._~]$');
}
