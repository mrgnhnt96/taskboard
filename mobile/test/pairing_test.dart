import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/connect/pair_link.dart';
import 'package:taskboard_phone/connect/pair_session.dart';
import 'package:taskboard_phone/connect/surroundings.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/sign/keys.dart';
import 'package:taskboard_phone/sign/signer.dart';
import 'package:taskboard_phone/stand_in/keys.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/surroundings.dart';
import 'package:taskboard_phone/store/macs.dart';

import 'support.dart';

const code = 'tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE';

void main() {
  final pairing = fixtures.object('pairing'), request = pairing['request']! as Json;

  String linkTo(String mac) =>
      'taskboard-pair://v1?mac=$mac&name=Studio&url=https%3A%2F%2F192.168.1.20%3A8443'
      '&cert=${StandInMac(fixtures).cert}&code=$code';

  StandInMac waiting() => StandInMac(fixtures)..code = code;

  (PairSession, Future<void>) start(StandInMac mac, {StandInSurroundings? around, StandInKeys? keys}) {
    final session = PairSession(
      PairLink(linkTo(StandInMac.first), debug: true),
      phoneName: "Alex's iPhone",
      model: 'iPhone18,1',
      keyStore: keys ?? StandInKeys(fixtures),
      wire: mac,
      surroundings: around ?? StandInSurroundings(),
      pace: quick,
    );
    addTearDown(session.dispose);
    return (session, session.run());
  }

  test('links', () {
    for (final one in (pairing['links']! as List<Object?>).cast<Json>()) {
      final text = one['link']! as String, link = PairLink(text, debug: true);
      expect(
        (link.mac, link.name, '${link.url}', link.cert, link.code),
        (one['mac'], one['name'], one['url'], one['cert'], one['code']),
      );
      expect(() => PairLink(text, debug: false), one['release_app'] == true ? returnsNormally : throwsA(anything));
    }
    for (final one in (pairing['refused_links']! as List<Object?>).cast<Json>()) {
      final problem = one['why'] == 'a newer kind of link' ? PairLinkProblem.newer : PairLinkProblem.refused;
      expect(() => PairLink(one['link']! as String, debug: true), throwsA(problem), reason: '${one['why']}');
    }
    for (final text in ['https://example.com', '', 'taskboard-pair://v1?mac=mac_1&name=A', linkTo('../../etc')]) {
      expect(() => PairLink(text), throwsA(PairLinkProblem.notALink), reason: text);
    }
  });

  test('what’s signed, and the check number', () {
    final headers = (request['headers']! as Json).cast<String, String>(), keys = StandInKeys(fixtures).pair;
    final signer = Signer(mac: StandInMac.first, phone: Signer.pairing, keys: keys);
    for (final (face, lines) in [(false, 'lines'), (true, 'face_lines')]) {
      final made = signer.lines(
        method: 'POST',
        target: request['target']! as String,
        body: utf8.encode(request['body']! as String),
        stamp: Stamp(int.parse(headers['X-Phone-Time']!), headers['X-Phone-Nonce']!),
        face: face,
      );
      expect(made, request[lines]);
    }
    expect(checkNumber(code: code, request: keys.request.point, face: keys.face.point), pairing['check']);
  });

  test('confirmed on the Mac', () async {
    final mac = waiting(), keys = StandInKeys(fixtures);
    final (session, run) = start(mac, keys: keys);
    await eventually(() => mac.isAskedToPair && session.step is PairConfirm);
    final step = session.step as PairConfirm;
    expect(step.check, pairing['check']);
    expect(step.until.isAfter(DateTime.now()), isTrue);
    expect(session.made, isNull);

    // The body is what the fixtures have.
    final sent = mac.asked.first, known = jsonDecode(request['body']! as String) as Json, body = sent.fields;
    expect((sent.target, sent.headers['X-Phone-Id'], sent.face), (request['target'], 'pair', true));
    expect(body.keys, unorderedEquals(known.keys));
    expect(body['name'], "Alex's iPhone");
    for (final key in ['request_key', 'face_key']) {
      expect((body[key]! as Json)['type'], 'software', reason: 'The simulator says so');
      expect((body[key]! as Json)['public'], (known[key]! as Json)['public']);
    }

    mac.decide();
    await run;
    expect(session.step, isA<Paired>());
    expect(session.made!.saved, mac.record);

    // What came of it connects.
    final macs = Macs(standInWorld([mac], folder: temporaryFolder(), pace: quick))..foreground();
    addTearDown(macs.background);
    await macs.add(session.made!.saved, session.made!.keys);
    await eventually(() => macs.all.single.isConnected);
  });

  test('turned down, or too late', () async {
    for (final (code, kind) in [('declined', PairTrouble.declined), ('expired', PairTrouble.expired)]) {
      final mac = waiting();
      final (session, run) = start(mac);
      await eventually(() => mac.isAskedToPair);
      mac.decide((code: code, text: 'No.'));
      await run;
      final problem = (session.step as PairFailed).problem;
      expect((problem.kind, problem.text, session.made), (kind, 'No.', null));
    }
  });

  test('a code that’s no good any more', () async {
    final (session, run) = start(waiting()..code = 'another');
    await run;
    final problem = (session.step as PairFailed).problem;
    expect((problem.kind, problem.code), (PairTrouble.refused, RefusalCode.badCode));
    expect(problem.text, 'That code has expired. Show a new one on the Mac.');
  });

  /// Something in between showed the Mac other keys than this phone's.
  test('other digits', () async {
    final (session, run) = start(waiting()..check = '123456');
    await run;
    expect((session.step as PairFailed).problem.kind, PairTrouble.checkDiffers);
    expect(session.made, isNull);
  });

  test('no face, no pairing', () async {
    for (final (error, kind) in [
      (KeyError.cancelled, PairTrouble.faceCancelled),
      (KeyError.faceUnavailable, PairTrouble.faceUnavailable),
    ]) {
      final mac = waiting(), keys = StandInKeys(fixtures);
      keys.pair.refuses = error;
      final (session, run) = start(mac, keys: keys);
      await run;
      expect((session.step as PairFailed).problem.kind, kind);
      expect(mac.asked, isEmpty);
    }
  });

  test('dropped while it waits', () async {
    final mac = waiting();
    final (session, run) = start(mac);
    await eventually(() => mac.isAskedToPair && session.step is PairConfirm);
    mac.dropPairing();
    await eventually(() => mac.isAskedToPair);
    mac.decide();
    await run;
    expect(session.step, isA<Paired>());
    expect(mac.asked, hasLength(2));
    expect(mac.asked.first.body, mac.asked.last.body);
  });

  test('over Bonjour', () async {
    final mac = waiting()..answersAt = {moved};
    final (session, run) = start(mac, around: StandInSurroundings(look: {mac.id: Found(moved)}));
    await eventually(() => mac.isAskedToPair);
    mac.decide();
    await run;
    expect(session.made!.saved.addresses.local, isNotNull);
  });

  test('not at all', () async {
    for (final (look, why) in <(Look?, WhyNot)>[(null, WhyNot.notFound), (const Denied(), WhyNot.noPermission)]) {
      final around = StandInSurroundings(look: {StandInMac.first: ?look});
      final (session, run) = start(waiting()..answersAt = {}, around: around);
      await run;
      final problem = (session.step as PairFailed).problem;
      expect((problem.kind, problem.why), (PairTrouble.unreachable, why));
    }
  });
}
