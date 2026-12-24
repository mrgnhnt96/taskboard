import 'dart:async';
import 'dart:io';
import 'dart:math';
import 'dart:typed_data';

import '../sign/coding.dart';
import 'address.dart';
import 'turn.dart';

/// One signed request, and the address it goes to.
class WireRequest {
  const WireRequest({
    required this.address,
    required this.target,
    this.method = 'GET',
    this.headers = const {},
    this.body,
    this.timeout = const Duration(seconds: 30),
    this.until,
  });

  final Uri address;

  /// The path and query, exactly as signed.
  final String target;
  final String method;
  final Map<String, String> headers;
  final Uint8List? body;

  /// How long nothing may come, or go, before it counts as lost.
  final Duration timeout;

  /// Nobody waits for the answer once this is over, so it isn't sent any more.
  final Turn? until;
}

class Answer {
  Answer(this.status, Map<String, String> headers, [this.body = const []])
    : headers = {for (final MapEntry(:key, :value) in headers.entries) key.toLowerCase(): value};

  final int status;

  /// Their names are in lowercase.
  final Map<String, String> headers;
  final List<int> body;

  String? header(String name) => headers[name.toLowerCase()];
}

/// An answer that keeps coming: the event stream.
class OpenAnswer {
  const OpenAnswer(this.head, this.bytes);

  /// What came first. Its body is empty while `bytes` has the rest.
  final Answer head;

  /// Dropping it closes the connection.
  final Stream<List<int>> bytes;
}

enum WireError implements Exception {
  /// The address didn't connect, or a server there isn't the Mac: nothing was sent.
  notSent,

  /// The connection dropped after sending. The Mac may have done it.
  lost,
}

/// Carries signed requests to a Mac and its answers back. The stand-in Mac is one too. Both throw a [WireError].
abstract interface class Wire {
  Future<Answer> send(WireRequest request);
  Future<OpenAnswer> open(WireRequest request);

  /// Drops the connections nothing is using, as they may have died while the phone slept or changed networks.
  void refresh();
  void close();
}

/// The real thing. On the local network it talks only to a server with the certificate pinned when pairing; on
/// Tailscale the usual checks apply. It never follows a redirect, and keeps no cookies or cache.
class HttpWire implements Wire {
  HttpWire(this._pin);

  final String? _pin;
  late HttpClient _client = _make();

  /// The longest an address may take to connect.
  static const _connect = Duration(seconds: 10);

  /// Trusts nobody by itself: [_open] checks the certificate.
  static final _pinned = SecurityContext(withTrustedRoots: false)
    ..minimumTlsProtocolVersion = TlsProtocolVersion.tls1_3;
  static final _trusted = SecurityContext(withTrustedRoots: true)
    ..minimumTlsProtocolVersion = TlsProtocolVersion.tls1_3;

  HttpClient _make() => HttpClient()
    ..userAgent = null
    ..findProxy = ((_) => 'DIRECT')
    ..idleTimeout = const Duration(seconds: 10)
    ..connectionFactory = (url, _, _) => _open(url);

  /// Only a connection to the Mac itself is handed back, so nothing of a request ever goes to another server.
  Future<ConnectionTask<Socket>> _open(Uri url) async {
    if (!url.isScheme('https')) return Socket.startConnect(url.host, url.port);
    if (isTailscale(url.host)) return SecureSocket.startConnect(url.host, url.port, context: _trusted);
    final task = await SecureSocket.startConnect(
      url.host,
      url.port,
      context: _pinned,
      // Its name, dates and issuer don't count. The fingerprint does, and it's checked once it's known which
      // certificate is the server's own.
      onBadCertificate: (_) => true,
    );
    return ConnectionTask.fromSocket(
      task.socket.then((socket) {
        final certificate = socket.peerCertificate;
        if (_pin != null && certificate != null && fingerprint(certificate.der) == _pin) return socket;
        socket.destroy();
        throw const HandshakeException('Not the pinned certificate');
      }),
      task.cancel,
    );
  }

  @override
  Future<Answer> send(WireRequest request) async {
    final response = await _begin(request);
    try {
      final body = BytesBuilder(copy: false);
      await for (final piece in response.timeout(request.timeout)) {
        body.add(piece);
      }
      return _answer(response, body.takeBytes());
    } on Exception {
      throw WireError.lost;
    }
  }

  @override
  Future<OpenAnswer> open(WireRequest request) async {
    final response = await _begin(request);
    if (response.statusCode == HttpStatus.ok) {
      final bytes = response.timeout(request.timeout).handleError((Object _) => throw WireError.lost);
      return OpenAnswer(_answer(response), bytes);
    }
    try {
      final body = BytesBuilder(copy: false);
      await for (final piece in response.timeout(request.timeout)) {
        body.add(piece);
        if (body.length >= 65536) break;
      }
      return OpenAnswer(_answer(response, body.takeBytes()), const Stream.empty());
    } on Exception {
      throw WireError.lost;
    }
  }

  Future<HttpClientResponse> _begin(WireRequest request) async {
    final url = Uri.parse('${request.address}${request.target}');
    // What's sent has to be what was signed.
    if ((url.hasQuery ? '${url.path}?${url.query}' : url.path) != request.target) throw WireError.notSent;
    final HttpClientRequest sending;
    try {
      final opening = _client.openUrl(request.method, url);
      sending = await opening.timeout(
        request.timeout < _connect ? request.timeout : _connect,
        onTimeout: () {
          // It may still connect, and then has to go.
          opening.then((late) => late.abort()).ignore();
          throw WireError.notSent;
        },
      );
    } on Exception {
      throw WireError.notSent;
    }
    if (request.until?.isOver ?? false) {
      sending.abort();
      throw WireError.notSent;
    }
    try {
      request.until?.onEnd(sending.abort);
      sending.followRedirects = false;
      request.headers.forEach((name, value) => sending.headers.set(name, value));
      if (request.body case final body?) {
        sending.contentLength = body.length;
        await _put(body, sending, request.timeout);
      }
      return await sending.close().timeout(request.timeout);
    } on Exception {
      sending.abort();
      throw WireError.lost;
    }
  }

  /// Hands a big body over piece by piece, so only one that stands still counts as lost, not one that takes long.
  static Future<void> _put(Uint8List body, HttpClientRequest sending, Duration timeout) async {
    if (body.length <= _piece) return sending.add(body);
    var isAnswered = false;
    // The Mac may turn it down before it has it all.
    final answer = sending.done.then((_) => isAnswered = true);
    for (var at = 0; at < body.length && !isAnswered; at += _piece) {
      sending.add(Uint8List.sublistView(body, at, min(at + _piece, body.length)));
      await Future.any([sending.flush(), answer]).timeout(timeout);
    }
  }

  static const _piece = 64 * 1024;

  static Answer _answer(HttpClientResponse response, [List<int> body = const []]) {
    final headers = <String, String>{};
    response.headers.forEach((name, values) => headers[name] = values.join(', '));
    return Answer(response.statusCode, headers, body);
  }

  @override
  void refresh() {
    _client.close();
    _client = _make();
  }

  @override
  void close() => _client.close(force: true);
}
