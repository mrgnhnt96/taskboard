import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:taskboard_phone/sign/coding.dart';
import 'package:taskboard_phone/stand_in/keys.dart';
import 'package:taskboard_phone/stand_in/p256.dart';

import 'support.dart';

/// What the server does with a request.
sealed class Reply {}

/// Says this and hangs up.
class Says extends Reply {
  Says(this.text);
  final String text;
}

/// Says this and keeps the connection.
class Starts extends Reply {
  Starts(this.text);
  final String text;
}

class HangsUp extends Reply {}

class SaysNothing extends Reply {}

/// A small HTTPS server on this machine, with a certificate it made itself as the Mac's is. Its key is one of the
/// contract's fixtures.
class HttpsServer {
  HttpsServer._(this._server, this._reply) {
    _server.listen(_serve, onError: (Object _) {});
  }

  static Future<HttpsServer> start(Reply Function(String request) reply) async {
    final context = SecurityContext(withTrustedRoots: false)
      ..useCertificateChainBytes(_pem('CERTIFICATE', certificate))
      ..usePrivateKeyBytes(_pem('EC PRIVATE KEY', _privateKey));
    return HttpsServer._(await SecureServerSocket.bind('127.0.0.1', 0, context), reply);
  }

  final SecureServerSocket _server;
  final Reply Function(String) _reply;

  /// Every request it got.
  final heard = <String>[];
  final _open = <Socket>[];

  Uri get url => Uri.parse('https://127.0.0.1:${_server.port}');
  static String get pin => fingerprint(certificate);

  void say(String text) => _open.last.write(text);

  Future<void> stop() async {
    await _server.close();
    for (final socket in _open) {
      socket.destroy();
    }
  }

  void _serve(Socket socket) {
    _open.add(socket);
    socket.done.ignore();
    socket.listen((data) {
      heard.add(utf8.decode(data));
      switch (_reply(heard.last)) {
        case Says(:final text):
          socket
            ..write(text)
            ..close().ignore();
        case Starts(:final text):
          socket.write(text);
        case HangsUp():
          socket.destroy();
        case SaysNothing():
      }
    }, onError: (Object _) {});
  }

  // Its certificate

  static final _key = StandInKeys.key(fixtures, 'stranger', 'software');
  static final Uint8List _public = fromBase64url(_key.public.point)!;
  static final _curve = _item(0x06, [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07]);

  static final Uint8List _privateKey = _item(0x30, [
    ..._item(0x02, [1]),
    ..._item(0x04, _key.private),
    ..._item(0xa0, _curve),
    ..._item(0xa1, _item(0x03, [0, ..._public])),
  ]);

  static final Uint8List certificate = () {
    final ecdsaSha256 = _item(0x30, _item(0x06, [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]));
    final name = _item(
      0x30,
      _item(0x31, _item(0x30, [..._item(0x06, [0x55, 0x04, 0x03]), ..._item(0x0c, utf8.encode('Test Mac'))])),
    );
    final inside = _item(0x30, [
      ..._item(0xa0, _item(0x02, [2])),
      ..._item(0x02, [1]),
      ...ecdsaSha256,
      ...name,
      ..._item(0x30, [
        ..._item(0x17, utf8.encode('260101000000Z')),
        ..._item(0x17, utf8.encode('460101000000Z')),
      ]),
      ...name,
      ..._item(0x30, [
        ..._item(0x30, [..._item(0x06, [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01]), ..._curve]),
        ..._item(0x03, [0, ..._public]),
      ]),
    ]);
    final signature = P256.sign(_key.private, inside);
    return _item(0x30, [
      ...inside,
      ...ecdsaSha256,
      ..._item(0x03, [
        0,
        ..._item(0x30, [..._integer(signature.sublist(0, 32)), ..._integer(signature.sublist(32))]),
      ]),
    ]);
  }();

  static Uint8List _integer(List<int> bytes) {
    final short = [...bytes.skipWhile((byte) => byte == 0)];
    return _item(0x02, [if (short.isEmpty || short.first > 127) 0, ...short]);
  }

  static Uint8List _item(int tag, List<int> inside) {
    final count = inside.length;
    return Uint8List.fromList([
      tag,
      if (count > 255) ...[0x82, count >> 8, count & 255] else if (count > 127) ...[0x81, count] else count,
      ...inside,
    ]);
  }

  static List<int> _pem(String kind, List<int> der) =>
      utf8.encode('-----BEGIN $kind-----\n${base64.encode(der)}\n-----END $kind-----\n');
}
