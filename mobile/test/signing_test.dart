import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/connect/wire.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/sign/coding.dart';
import 'package:taskboard_phone/sign/keys.dart';
import 'package:taskboard_phone/sign/signer.dart';
import 'package:taskboard_phone/stand_in/keys.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/p256.dart';

import 'support.dart';

/// One signed request of signing.json. `signed` has what was signed where that isn't what's sent.
class Case {
  Case(this._json);

  final Json _json;

  String get name => _json['name']! as String;
  String get method => _json['method']! as String;
  String get target => _json['target']! as String;
  Map<String, String> get headers => (_json['headers']! as Json).cast();
  String get lines => _json['lines']! as String;
  String? get faceLines => _json['face_lines'] as String?;
  int get status => _json['status']! as int;
  String? get code => _json['code'] as String?;
  int get oldest => _json['mac_min_api'] as int? ?? Signer.api;
  int get newest => _json['mac_api'] as int? ?? Signer.api;

  String? signed(String field) => (_json['signed'] as Json?)?[field] as String?;
  static Uint8List? _bytes(String? text) => text == null ? null : utf8.encode(text);
  Uint8List? get body => _bytes(_json['body'] as String?);
  Uint8List? get signedBody => _bytes(signed('body')) ?? body;

  Signer get signer => Signer(
    mac: signed('mac') ?? StandInMac.first,
    phone: signed('phone') ?? headers['X-Phone-Id']!,
    keys: StandInKeys(fixtures).pair,
  );
  Stamp get stamp => Stamp(int.parse(headers['X-Phone-Time']!), signed('nonce') ?? headers['X-Phone-Nonce']!);

  String ownLines({bool face = false}) => signer.lines(
    method: signed('method') ?? method,
    target: signed('target') ?? target,
    body: signedBody,
    stamp: stamp,
    face: face,
  );
}

void main() {
  final signing = fixtures.object('signing');
  final cases = [for (final json in signing['cases']! as List<Object?>) Case(json! as Json)];

  bool holds(String? signature, String key, String lines) {
    final public = ((signing['keys']! as Json)[key]! as Json)['public']! as String;
    return P256.holds(fromBase64url(public)!, utf8.encode(lines), fromBase64url(signature!)!);
  }

  for (final one in cases) {
    test('${one.name}: the lines and signatures of the contract', () {
      expect(one.ownLines(), one.lines);
      expect(holds(one.headers['X-Phone-Signature'], one.signed('key') ?? 'request', one.lines), isTrue);
      if (one.faceLines case final lines?) {
        expect(one.ownLines(face: true), lines);
        expect(holds(one.headers['X-Phone-Face-Signature'], one.signed('face_key') ?? 'face', lines), isTrue);
      }
    });

    test('${one.name}: the stand-in Mac answers as the real one', () async {
      final mac = StandInMac(fixtures)
        ..now = signing['now']! as int
        ..takesSoftwareKeys = one.code != 'software_key'
        ..speaks = (oldest: one.oldest, newest: one.newest);
      final request = WireRequest(
        address: StandInMac.local,
        target: one.target,
        method: one.method,
        headers: one.headers,
        body: one.body,
      );
      if (one.code == 'replayed') expect((await mac.send(request)).status, 200);
      final answer = await mac.send(request);
      expect(answer.status, one.status);
      if (one.code case final code?) expect(wordFor(Refused.from(answer).code), code);
    });
  }

  for (final one in cases.where((one) => one.status == 200)) {
    test('${one.name}: what this app sends holds too', () async {
      final face = one.faceLines == null ? null : FacePrompt('');
      final headers = await one.signer.headers(
        method: one.method,
        target: one.target,
        body: one.signedBody,
        stamp: one.stamp,
        face: face == null ? null : await one.signer.keys.unlock(''),
      );
      expect(headers.keys, unorderedEquals(one.headers.keys));
      for (final name in ['X-Phone-Api', 'X-Phone-Id', 'X-Phone-Time', 'X-Phone-Nonce']) {
        expect(headers[name], one.headers[name]);
      }
      expect(holds(headers['X-Phone-Signature'], 'request', one.lines), isTrue);
      if (one.faceLines case final lines?) expect(holds(headers['X-Phone-Face-Signature'], 'face', lines), isTrue);
    });
  }

  test('a signature is for one key and one text', () {
    final key = StandInKeys.key(fixtures, 'request', 'software'), other = StandInKeys.key(fixtures, 'face', 'software');
    final data = utf8.encode('one'), signature = P256.sign(key.private, data);
    final point = fromBase64url(key.public.point)!;
    expect(P256.holds(point, data, signature), isTrue);
    expect(P256.holds(point, utf8.encode('two'), signature), isFalse);
    expect(P256.holds(fromBase64url(other.public.point)!, data, signature), isFalse);
    expect(P256.holds(point, data, Uint8List(64)), isFalse);
  });

  test('no two stamps are the same', () {
    final one = Stamp.now(), other = Stamp.now(ahead: 300000);
    expect(one.nonce, isNot(other.nonce));
    expect(fromBase64url(one.nonce), hasLength(16));
    expect(other.time - one.time, inInclusiveRange(299000, 301000));
  });

  test('base64url without padding, and nothing else', () {
    expect(base64url([0xfb, 0xff]), '-_8');
    expect(fromBase64url('-_8'), [0xfb, 0xff]);
    for (final bad in ['-_8=', '+/8', 'a b', 'a']) {
      expect(fromBase64url(bad), isNull, reason: bad);
    }
  });
}
