import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/connect/address.dart';
import 'package:taskboard_phone/connect/reach.dart';
import 'package:taskboard_phone/connect/surroundings.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/sign/coding.dart';
import 'package:taskboard_phone/connect/turn.dart';
import 'package:taskboard_phone/stand_in/surroundings.dart';

import 'support.dart';

void main() {
  final connection = fixtures.object('connection');
  final certificate = connection['certificate']! as Json;

  test('which addresses each build connects to', () {
    for (final one in (connection['addresses']! as List<Object?>).cast<Json>()) {
      final url = one['url']! as String, isLocal = one['field'] == 'local_url';
      for (final (debug, field) in [(false, 'release'), (true, 'debug')]) {
        final address = isLocal ? localAddress(url, debug: debug) : awayAddress(url);
        expect(address != null, one[field], reason: '$url in a $field build');
      }
    }
  });

  test('refuses every address that isn’t plainly the Mac’s', () {
    for (final bad in [
      'https://192.168.1.20',
      'https://192.168.1.20:8443/',
      'https://192.168.1.20:8443/path',
      'https://192.168.1.20:8443?a=b',
      'https://me@192.168.1.20:8443',
      'https://192.168.1.20.example.com:8443',
      'https://192.168.1:8443',
      'https://192.168.001.020:8443',
      'https://0xc0a80114:8443',
      'https://3232235796:8443',
      'https://172.32.0.1:8443',
      'https://[fe80::1]:8443',
      'https://[fd00::1%25en0]:8443',
      'https://[::1]:8443',
      'ftp://192.168.1.20:8443',
      '',
    ]) {
      expect(localAddress(bad, debug: true), isNull, reason: bad);
    }
    for (final bad in [
      'http://studio.tail1234.ts.net',
      'https://ts.net',
      'https://.ts.net',
      'https://evilts.net',
      'https://studio.ts.net.example.com',
      'https://studio.tail1234.ts.net/x',
      'https://a@studio.tail1234.ts.net',
    ]) {
      expect(awayAddress(bad), isNull, reason: bad);
    }
  });

  test('a certificate’s fingerprint', () {
    expect(fingerprint(base64.decode(certificate['der']! as String)), certificate['fingerprint']);
  });

  for (final one in (connection['reach']! as List<Object?>).cast<Json>()) {
    test('finds the Mac: ${one['name']}', () async {
      final local = Uri.parse('https://192.168.1.20:8443'), moved = Uri.parse('https://192.168.1.77:8443');
      final away = switch (one['away_url']) {
        final String url => Uri.parse(url),
        _ => null,
      };
      final urls = {'local_url': local, 'bonjour': moved, 'away_url': away};
      final connects = textsOf(one['connects']).map((way) => urls[way]).toSet();
      const mac = 'mac_5dQ0hZ7rTqWc';
      final Look? look = one['permission'] == false
          ? const Denied()
          : connects.contains(moved)
          ? Found(moved)
          : null;
      final reached = await Reach(
        mac: mac,
        cert: certificate['fingerprint']! as String,
        local: local,
        away: away,
        onLocalNetwork: one['on_local_network']! as bool,
        surroundings: StandInSurroundings(look: {mac: ?look}),
        pace: quick,
        answers: (address, _) async => connects.contains(address),
      ).find(Turn());
      final way = switch (one['uses']) {
        'local_url' => Way.saved,
        'bonjour' => Way.bonjour,
        'away_url' => Way.away,
        _ => null,
      };
      expect(reached.wayIn?.way, way);
      expect(reached.wayIn?.url, way == null ? isNull : urls[one['uses']]);
      expect(reached.why == null ? null : wordFor(reached.why!), one['reason']);
    });
  }
}
