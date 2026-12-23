import 'package:flutter/foundation.dart';

import '../sign/coding.dart';
import 'address.dart';

enum PairLinkProblem implements Exception {
  /// It isn't one of ours.
  notALink,

  /// It's from a newer Mac: this app needs an update.
  newer,

  /// It leads somewhere this app doesn't connect to.
  refused,
}

/// What the code on the Mac's screen says.
class PairLink {
  const PairLink._({required this.mac, required this.name, required this.url, required this.cert, required this.code});

  /// Throws a [PairLinkProblem].
  factory PairLink(String text, {bool debug = kDebugMode}) {
    final parts = Uri.tryParse(text.trim());
    if (parts == null || !parts.isScheme(scheme)) throw PairLinkProblem.notALink;
    if (parts.host != 'v1') throw PairLinkProblem.newer;
    final Map<String, List<String>> all;
    try {
      // A plus is a plus here: the Mac escapes a space as %20.
      all = Uri(query: parts.query.replaceAll('+', '%2B')).queryParametersAll;
    } on ArgumentError {
      throw PairLinkProblem.notALink;
    } on FormatException {
      throw PairLinkProblem.notALink;
    }
    String? value(String name) => all[name]?.first;
    final (mac, name, code, address) = (value('mac'), value('name'), value('code'), value('url'));
    if (mac == null || !isId(mac) || name == null || code == null || address == null) throw PairLinkProblem.notALink;
    if (fromBase64url(code)?.length != 32) throw PairLinkProblem.notALink;
    final url = localAddress(address, debug: debug);
    if (url == null) throw PairLinkProblem.refused;
    final cert = value('cert');
    final isPinned = cert != null && fromBase64url(cert)?.length == 32;
    if (url.isScheme('https') ? !isPinned : cert != null) throw PairLinkProblem.refused;
    return PairLink._(mac: mac, name: name, url: url, cert: cert, code: code);
  }

  static const scheme = 'taskboard-pair';

  final String mac;
  final String name;
  final Uri url;

  /// The fingerprint of the Mac's certificate. Null only for a debug build's plain localhost address.
  final String? cert;
  final String code;

  /// Ids name files and keychain items, and are lines of what's signed.
  static bool isId(String text) => _id.hasMatch(text);
  static final _id = RegExp(r'^[A-Za-z0-9_-]{1,64}$');
}
