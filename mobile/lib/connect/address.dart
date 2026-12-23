import 'dart:io';

import 'package:flutter/foundation.dart';

final _plain = RegExp(r'^(https?)://(\[[^\]]*\]|[^\[\]:/?#@]+)(:\d+)?$');

/// The addresses this app may talk to. Anything else is refused, wherever it came from.
///
/// This one is `https`, a port, and an IP address that only exists on a private network. A debug build also takes this
/// Mac's own localhost, plain `http` included.
Uri? localAddress(String text, {bool debug = kDebugMode}) {
  final parts = _plain.firstMatch(text);
  if (parts == null || parts[3] == null) return null;
  final host = parts[2]!;
  final isOwn = debug && (host == 'localhost' || host == '127.0.0.1');
  return isOwn || parts[1] == 'https' && _isPrivate(host) ? Uri.tryParse(text) : null;
}

/// `https` to a Tailscale name.
Uri? awayAddress(String text) {
  final parts = _plain.firstMatch(text);
  if (parts == null || parts[1] != 'https' || !isTailscale(parts[2]!)) return null;
  return Uri.tryParse(text);
}

/// Whether iOS's own checks of a certificate apply to a host, and not the pinned one.
bool isTailscale(String host) => host.length > 7 && host.toLowerCase().endsWith('.ts.net');

bool _isPrivate(String host) {
  if (host.startsWith('[')) {
    final inside = host.substring(1, host.length - 1);
    if (inside.contains('%')) return false;
    final address = InternetAddress.tryParse(inside);
    return address?.type == InternetAddressType.IPv6 && address!.rawAddress.first & 0xfe == 0xfc;
  }
  final octets = [for (final part in host.split('.')) int.tryParse(part) ?? -1];
  if (octets.length != 4 || octets.any((octet) => octet < 0 || octet > 255) || octets.join('.') != host) return false;
  return switch (octets) {
    [10, ...] || [192, 168, ...] || [169, 254, ...] => true,
    [172, final second, ...] => second >= 16 && second <= 31,
    _ => false,
  };
}
