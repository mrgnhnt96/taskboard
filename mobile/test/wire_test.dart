import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/connect/event_lines.dart';
import 'package:taskboard_phone/connect/turn.dart';
import 'package:taskboard_phone/connect/wire.dart';
import 'package:taskboard_phone/sign/coding.dart';

import 'https_server.dart';
import 'support.dart';

/// The real connection, against a server with a certificate it made itself, as the Mac's is.
void main() {
  Future<HttpsServer> serve(Reply Function(String) reply) async {
    final server = await HttpsServer.start(reply);
    addTearDown(server.stop);
    return server;
  }

  HttpWire wireTo(String? pin) {
    final wire = HttpWire(pin);
    addTearDown(wire.close);
    return wire;
  }

  WireRequest get(HttpsServer server, {Duration timeout = const Duration(seconds: 5), Turn? until}) =>
      WireRequest(address: server.url, target: '/tasks/api/search?q=a%20b%2Fc', timeout: timeout, until: until);

  WireRequest post(HttpsServer server) =>
      WireRequest(address: server.url, target: '/tasks/api/goals/3', method: 'POST', body: utf8.encode('{}'));

  test('the pinned certificate, and the target as it was signed', () async {
    final server = await serve((_) => Says('HTTP/1.1 200 OK\r\nX-Taskboard-Mac: mac_1\r\nContent-Length: 2\r\n\r\n{}'));
    final answer = await wireTo(HttpsServer.pin).send(get(server));
    expect((answer.status, answer.header('x-taskboard-mac'), utf8.decode(answer.body)), (200, 'mac_1', '{}'));
    expect(server.heard.single, startsWith('GET /tasks/api/search?q=a%20b%2Fc HTTP/1.1\r\n'));
  });

  /// Another certificate, however good its name and dates: nothing is sent to that server.
  test('another certificate', () async {
    final server = await serve((_) => Says('HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n'));
    for (final pin in [fingerprint(utf8.encode('another')), null]) {
      final wire = wireTo(pin);
      await expectLater(wire.send(get(server)), throwsA(WireError.notSent));
      await expectLater(wire.send(post(server)), throwsA(WireError.notSent));
      await expectLater(wire.open(get(server)), throwsA(WireError.notSent));
    }
    expect(server.heard, isEmpty);
  });

  test('nobody there', () async {
    final server = await serve((_) => HangsUp()), request = get(server);
    await server.stop();
    await expectLater(wireTo(HttpsServer.pin).send(request), throwsA(WireError.notSent));
  });

  /// The request got there and the answer didn't: it may have been done, and it isn't sent twice.
  test('hung up on', () async {
    final server = await serve((_) => HangsUp());
    await expectLater(wireTo(HttpsServer.pin).send(post(server)), throwsA(WireError.lost));
    await aWhile();
    expect(server.heard.join(), endsWith('\r\n\r\n{}'));
    expect('POST '.allMatches(server.heard.join()), hasLength(1));
  });

  group('a big file', () {
    final file = Uint8List(3 * 1024 * 1024)..fillRange(0, 3 * 1024 * 1024, 0x61);

    WireRequest upload(HttpsServer server, {Turn? until}) => WireRequest(
      address: server.url,
      target: '/tasks/api/phone/files',
      method: 'POST',
      body: file,
      timeout: const Duration(seconds: 5),
      until: until,
    );

    test('gets there whole', () async {
      var got = 0;
      final server = await serve((part) {
        got += 'a'.allMatches(part.split('\r\n\r\n').last).length;
        return got < file.length ? SaysNothing() : Says('HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}');
      });
      expect((await wireTo(HttpsServer.pin).send(upload(server))).status, 200);
      expect(got, file.length);
    });

    test('stops going once nobody wants it there', () async {
      final turn = Turn();
      var got = 0;
      final server = await serve((part) {
        got += part.length;
        if (got > 256 * 1024) turn.end();
        return SaysNothing();
      });
      await expectLater(wireTo(HttpsServer.pin).send(upload(server, until: turn)), throwsA(anything));
      await aWhile();
      final then = got;
      await aWhile();
      expect(got, then);
      expect(got, lessThan(file.length));
    });
  });

  test('no answer', () async {
    final server = await serve((_) => SaysNothing());
    final request = get(server, timeout: const Duration(milliseconds: 500));
    await expectLater(wireTo(HttpsServer.pin).send(request), throwsA(WireError.lost));
  });

  test('stops waiting when nobody wants the answer any more', () async {
    final server = await serve((_) => SaysNothing()), turn = Turn(), since = Stopwatch()..start();
    final asking = expectLater(
      wireTo(HttpsServer.pin).send(get(server, until: turn)),
      throwsA(isA<WireError>()),
    );
    await eventually(() => server.heard.isNotEmpty);
    turn.end();
    await asking;
    expect(since.elapsed, lessThan(const Duration(seconds: 3)));
  });

  test('follows no redirects', () async {
    final server = await serve(
      (_) => Says('HTTP/1.1 307 Temporary Redirect\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n'),
    );
    expect((await wireTo(HttpsServer.pin).send(get(server))).status, 307);
    expect(server.heard, hasLength(1));
  });

  const stream = 'HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n';

  test('a stream as it comes', () async {
    final server = await serve((_) => Starts('${stream}event: hello\ndata: {}\n\n'));
    final open = await wireTo(HttpsServer.pin).open(get(server));
    expect(open.head.status, 200);
    final lines = EventLines(), got = <String>[];
    await for (final piece in open.bytes) {
      got.addAll([for (final one in lines.read(piece)) one.event]);
      if (got.length == 1) server.say('id: 1\nevent: task\ndata: {}\n\n');
      if (got.length == 2) break;
    }
    expect(got, ['hello', 'task']);
  });

  test('a silent stream is lost', () async {
    final server = await serve((_) => Starts('$stream: hi\n')), since = Stopwatch()..start();
    final open = await wireTo(HttpsServer.pin).open(get(server, timeout: const Duration(seconds: 1)));
    await expectLater(open.bytes.drain<void>(), throwsA(WireError.lost));
    expect(since.elapsed, lessThan(const Duration(seconds: 4)));
  });

  test('a refused stream', () async {
    const body = '{"error":"No.","code":"unpaired"}';
    final server = await serve(
      (_) => Says('HTTP/1.1 401 Unauthorized\r\nContent-Length: ${body.length}\r\n\r\n$body'),
    );
    final open = await wireTo(HttpsServer.pin).open(get(server));
    expect((open.head.status, Refused.from(open.head).code), (401, RefusalCode.unpaired));
  });
}
