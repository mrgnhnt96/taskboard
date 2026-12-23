import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/mac_client.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/api/read.dart';
import 'package:taskboard_phone/connect/event_lines.dart';
import 'package:taskboard_phone/connect/mac_link.dart';
import 'package:taskboard_phone/connect/reach.dart';
import 'package:taskboard_phone/connect/surroundings.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/mac_event.dart';
import 'package:taskboard_phone/stand_in/keys.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/surroundings.dart';
import 'package:taskboard_phone/store/contents.dart';

import 'support.dart';

void main() {
  final scripts = fixtures.objects('stream');

  test('reads the stream however it’s cut up', () {
    for (final script in scripts) {
      final raw = utf8.encode(script['raw']! as String), events = (script['events']! as List<Object?>).cast<Json>();
      for (final size in [1, 7, raw.length]) {
        final lines = EventLines();
        final read = [
          for (var at = 0; at < raw.length; at += size)
            ...lines.read(raw.sublist(at, (at + size).clamp(0, raw.length))),
        ];
        expect([for (final one in read) one.id], [for (final event in events) event['id']]);
        expect([for (final one in read) one.event], [for (final event in events) event['event']]);
        expect([for (final one in read) jsonDecode(one.data)], [for (final event in events) event['data']]);
      }
    }
  });

  test('odd lines', () {
    final read = EventLines().read(
      utf8.encode(': keepalive\n\nid: 1\n\nevent: a\r\ndata: {\r\ndata: }\r\n\r\ndata:x\n\nevent: b\ndata: cut'),
    );
    expect([...read], [(id: null, event: 'a', data: '{\n}'), (id: null, event: 'message', data: 'x')]);
  });

  /// The fixtures one after the other, as one phone would live them: each stream carries on from the last id.
  test('lives through every script', () async {
    final mac = StandInMac(fixtures)..opening = scripts.first['raw']! as String;
    final link = MacLink(
      client: MacClient(mac: mac.id, phone: StandInMac.phone, keys: StandInKeys(fixtures).pair, wire: mac),
      cert: mac.cert,
      addresses: mac.record.addresses,
      surroundings: StandInSurroundings(),
      pace: quick,
    );
    addTearDown(link.dispose);
    var got = <MacEvent>[];
    link
      ..onEvent = (event) {
        got.add(event);
      }
      ..start();
    for (final (place, script) in scripts.indexed) {
      final name = script['name']! as String;
      final known = [...EventLines().read(utf8.encode(script['raw']! as String)).map(MacEvent.from).nonNulls];
      await eventually(() => got.length >= known.length, name);
      expect([for (final event in got) event.runtimeType], [for (final event in known) event.runtimeType], reason: name);
      expect(mac.streams.last.headers['Last-Event-ID'], script['last_event_id'], reason: name);
      got = [];
      if (place + 1 == scripts.length) break;
      mac
        ..opening = scripts[place + 1]['raw']! as String
        ..drop();
    }
    expect(link.state, const Unpaired());
  });

  test('carries on after a drop', () async {
    final setup = Setup(), store = await setup.connect(), tasks = store.tasks(goal: 'G3');
    await eventually(() => tasks.isLoaded);
    expect(store.state, const Connected(Way.saved));
    List<String?> lastIds() => [for (final stream in setup.mac.streams) stream.headers['Last-Event-ID']];
    expect(lastIds(), [null]);

    final task = tasks.rows.first;
    setup.mac.say('task', {'task': changed(task, {'title': 'Before'})});
    await eventually(() => tasks.rows.first.title == 'Before');
    setup.mac
      ..drop()
      ..say('task', {'task': changed(task, {'title': 'Meanwhile'})});
    await eventually(() => tasks.rows.first.title == 'Meanwhile');
    expect(lastIds(), [null, 'stand-in-1']);
    expect(setup.count('GET', '/phone/tasks'), 1, reason: 'The events said it all');
  });

  test('reads again after the Mac restarted', () async {
    final setup = Setup(), store = await setup.connect(), tasks = store.tasks(goal: 'G3');
    await eventually(() => tasks.isLoaded);
    final first = tasks.rows.first;
    setup.mac.say('task', {'task': changed(first, {'title': 'Gone with the restart'})});
    await eventually(() => tasks.rows.first.title == 'Gone with the restart');
    setup.mac.restart();
    await eventually(() => tasks.rows.first == first);
    expect(setup.count('GET', '/phone/tasks'), 2);
  });

  test('reads again when the first stream said nothing to carry on from', () async {
    final setup = Setup(), store = await setup.connect(), tasks = store.tasks(goal: 'G3');
    await eventually(() => tasks.isLoaded);
    setup.mac.drop();
    await eventually(() => setup.count('GET', '/phone/tasks') == 2);
    expect(setup.mac.streams, hasLength(2));
  });

  group('moving between networks', () {
    test('the local address goes first', () async {
      final setup = Setup(), store = await setup.connect();
      expect(store.state, const Connected(Way.saved));
      expect(setup.mac.asked.map((one) => one.address).toSet(), {StandInMac.local});
    });

    test('leaves home and comes back', () async {
      final setup = Setup(), store = await setup.connect(), mac = setup.mac;
      // Out of the door: the local address doesn't answer any more, and nothing says so.
      mac
        ..say('handled', {'project': 'webapp'})
        ..answersAt = {StandInMac.away}
        ..silentAt = {StandInMac.local};
      setup.around.move(onLocalNetwork: false);
      await eventually(() => store.state == const Connected(Way.away));
      expect(mac.streams.last.address, StandInMac.away);
      expect(mac.streams.last.headers['Last-Event-ID'], 'stand-in-1');

      // Home again, where the router gave the Mac another address.
      mac.answersAt = {StandInMac.away, moved};
      setup.around.show(Found(moved), of: mac.id);
      await eventually(() => store.state == const Connected(Way.bonjour));
      expect(mac.streams.last.address, moved);
      expect(mac.streams.last.headers['Last-Event-ID'], 'stand-in-1');
      expect((await store.read(Read.me)).phone.id, StandInMac.phone);
      expect(mac.asked.last.address, moved);
    });

    test('works without Tailscale', () async {
      final setup = Setup(mac: StandInMac(fixtures)..answersAt = {StandInMac.local}, addresses: onlyLocal);
      expect((await setup.connect()).state, const Connected(Way.saved));
    });

    test('finds the Mac at a new address', () async {
      final setup = Setup(
        mac: StandInMac(fixtures)..answersAt = {moved},
        around: StandInSurroundings(look: {StandInMac.first: Found(moved)}),
        addresses: onlyLocal,
      );
      expect((await setup.connect()).state, const Connected(Way.bonjour));
    });

    test('says why it can’t reach the Mac', () async {
      final setup = Setup(
        mac: StandInMac(fixtures)..answersAt = {},
        around: StandInSurroundings(onLocalNetwork: false),
        addresses: onlyLocal,
      );
      final store = await setup.add();
      setup.macs.foreground();
      await eventually(() => store.state == const CantReach(WhyNot.away));
      setup.around.move(onLocalNetwork: true);
      await eventually(() => store.state == const CantReach(WhyNot.notFound));
      setup.around.show(const Denied(), of: setup.mac.id);
      await eventually(() => store.state == const CantReach(WhyNot.noPermission));
      // Allowed again, and the Mac is awake.
      setup.around.show(null, of: setup.mac.id);
      setup.mac.answersAt = {StandInMac.local};
      await eventually(() => store.isConnected);
    });

    test('the background closes everything', () async {
      final setup = Setup(), store = await setup.connect();
      setup.macs.background();
      expect(store.state, const Off());
      final asked = setup.mac.asked.length;
      setup.mac.drop();
      setup.around.move(onLocalNetwork: false);
      await aWhile(200);
      expect(setup.mac.asked, hasLength(asked));
      setup.macs.foreground();
      await eventually(() => store.isConnected);
    });
  });
}
