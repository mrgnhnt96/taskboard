import 'dart:async';
import 'dart:io';

import 'package:clock/clock.dart';
import 'package:flutter/services.dart';

import '../api/call.dart';
import '../compose/listener.dart';
import '../connect/addresses.dart';
import '../connect/surroundings.dart';
import '../models/json.dart';
import '../native/phone.dart';
import '../start/opened.dart';
import '../store/macs.dart';
import 'alerts.dart';
import 'busy.dart';
import 'fixtures.dart';
import 'listener.dart';
import 'mac.dart';
import 'new_work.dart';
import 'releases.dart';
import 'surroundings.dart';

const _code = 'tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE';
const _tapped = 'tapped-';

/// Opens the app on stand-in Macs, to look at a screen without a real one: `--stand-in`, then any of `one` (a single
/// Mac), `new` (the first one is being connected), `down` (the last Mac doesn't answer), `offline` (none do), `away`
/// (another network), `denied` (no local network permission), `lost` (they stop answering after 8 seconds),
/// `sideways` (the phone is turned), `closed` (it's outside work hours), `settled` (nothing needs the owner),
/// `busy` (many goals, tasks and backlog items), `unplanned` (the first plan fails), `problem` (the first plan can't run),
/// `mute` (the phone may not listen), `tapped-T12` (the contract's push about T12 was tapped, or `tapped-idle` for the
/// first one of that kind).
Future<Opened?> standInLaunch(Phone phone) async {
  final place = phone.arguments.indexOf('--stand-in'), folder = phone.fixtures;
  if (place < 0 || folder == null) return null;
  return standIn(phone.arguments.skip(place + 1).toSet(), Fixtures(folder));
}

Future<Opened> standIn(Set<String> words, Fixtures fixtures) async {
  final all = [
    StandInMac(fixtures),
    if (!words.contains('one') && !words.contains('new')) StandInMac(fixtures, id: StandInMac.second, name: 'Laptop'),
  ];
  for (final mac in all) {
    _setDay(
      mac,
      fixtures,
      isClosed: words.contains('closed'),
      isSettled: words.contains('settled'),
      isIdle: words.contains('${_tapped}idle'),
    );
  }
  NewWork(all.first, failsToPlan: words.contains('unplanned'), hasProblem: words.contains('problem'));
  if (words.contains('busy')) Busy(all.first);
  for (final mac in all) {
    StandInReleases(mac, isBusy: mac == all.first && words.contains('busy'));
  }
  final tapped = words
      .where((word) => word.startsWith(_tapped))
      .map((word) => StandInAlerts.push(fixtures, word.substring(_tapped.length)))
      .firstOrNull;
  final isCut = words.any({'offline', 'away', 'denied'}.contains);
  for (final mac in all) {
    if (isCut || (words.contains('down') && mac == all.last)) mac.answersAt = {};
  }
  final surroundings = StandInSurroundings(
    onLocalNetwork: !words.contains('away'),
    look: {
      if (words.contains('denied'))
        for (final mac in all) mac.id: const Denied(),
    },
  );
  final folder = Directory.systemTemp.createTempSync('stand-in');
  final listener = StandInListener(trouble: words.contains('mute') ? ListenTrouble.denied : null);
  final world = standInWorld(all, folder: folder, surroundings: surroundings, listener: listener), macs = Macs(world);
  String? link;
  if (words.contains('new')) {
    final mac = all.single
      ..code = _code
      ..saysYes = true;
    link = Uri(
      scheme: 'taskboard-pair',
      host: 'v1',
      queryParameters: {
        'mac': mac.id,
        'name': mac.name,
        'url': '${StandInMac.local}',
        'cert': mac.cert,
        'code': _code,
      },
    ).toString();
  } else {
    for (final mac in all) {
      final record = mac.record.copyWith(
        addresses: words.contains('away') ? Addresses(local: StandInMac.local) : null,
        heard: isCut || words.contains('down') ? clock.now().subtract(const Duration(minutes: 29)) : null,
      );
      await macs.add(record, await world.keys.make());
    }
  }
  if (words.contains('sideways')) {
    await SystemChrome.setPreferredOrientations([DeviceOrientation.landscapeLeft]);
  }
  if (words.contains('lost')) {
    Timer(const Duration(seconds: 8), () {
      for (final mac in all) {
        mac
          ..answersAt = {}
          ..drop();
      }
    });
  }
  return Opened(macs, phoneName: 'iPhone', model: 'iPhone18,1', link: link, alerts: StandInAlerts(tapped: tapped));
}

/// The fixtures are from a day long gone. What's held goes out tomorrow, and what was closed was closed today.
void _setDay(
  StandInMac mac,
  Fixtures fixtures, {
  required bool isClosed,
  required bool isSettled,
  required bool isIdle,
}) {
  final now = clock.now(), next = DateTime(now.year, now.month, now.day + 1);
  final opens = '${next.toIso8601String().substring(0, 10)}T08:00';
  Json read(String route) =>
      fixtures.reads.firstWhere((read) => read.route == pathOf(route) && read.answer != null).answer!;
  void page(String route, List<Json> items) =>
      mac.answers['${Call.base}$route'] = {...read(route), 'items': items, 'total': items.length, 'next': null};
  List<Json> items(String route) => listOf(read(route)['items'], (item) => item);

  mac.heldUntil = opens;
  page('/phone/needs/held', [
    if (!isSettled)
      for (final item in items('/phone/needs/held')) {...item, 'held': {...item['held']! as Json, 'until': opens}},
  ]);
  page('/phone/needs/closed', [
    if (!isSettled)
      for (final item in items('/phone/needs/closed')) {...item, 'at': now.toUtc().toIso8601String()},
  ]);
  page('/phone/attachments?of=T14', [
    for (final item in items('/phone/attachments'))
      if (item['ref'] == 'T14') item,
  ]);
  if (isSettled) {
    page('/phone/needs', const []);
    page('/handled', const []);
  }
  if (isIdle) {
    page('/phone/goals', [
      ...items('/phone/goals'),
      for (final item in items('/phone/goals'))
        {...item, 'ref': 'G4', 'name': 'Order history', 'state': 'ready', 'done': 0, 'active': 0, 'needs': 0, 'now': <Json>[]},
    ]);
  }
  if (isClosed) {
    final about = read('/phone/mac');
    mac.answers['${Call.base}/phone/mac'] = {
      ...about,
      'hours': {'on': true, 'open': false, 'span': '8:00 AM to 8:00 PM, every day', 'next_open': opens},
    };
  }
}
