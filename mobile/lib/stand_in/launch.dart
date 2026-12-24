import 'dart:async';
import 'dart:io';

import 'package:clock/clock.dart';
import 'package:flutter/services.dart';

import '../api/call.dart';
import '../compose/listener.dart';
import '../compose/picker.dart';
import '../connect/addresses.dart';
import '../connect/surroundings.dart';
import '../models/json.dart';
import '../native/phone.dart';
import '../native/pick.dart';
import '../start/opened.dart';
import '../store/macs.dart';
import 'alerts.dart';
import 'busy.dart';
import 'fixtures.dart';
import 'listener.dart';
import 'mac.dart';
import 'new_work.dart';
import 'picker.dart';
import 'releases.dart';
import 'surroundings.dart';

const _code = 'tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE';
const _tapped = 'tapped-';
const _projects = [
  ['billing-service', 'field-notes', 'mobile-client', 'payments-api', 'studio-site', 'taskboard', 'webapp'],
  ['atlas-search', 'data-pipeline', 'design-system', 'studio-site-photo-archive'],
];

/// Opens the app on stand-in Macs, to look at a screen without a real one: `--stand-in`, then any of `one` (a single
/// Mac), `new` (the first one is being connected), `down` (the last Mac doesn't answer), `offline` (none do), `away`
/// (another network), `denied` (no local network permission), `lost` (they stop answering after 8 seconds),
/// `sideways` (the phone is turned), `closed` (it's outside work hours), `settled` (nothing needs the owner),
/// `busy` (many goals, tasks and backlog items), `asks` (its Midna asks before a working agent is stopped),
/// `flooded` (more waits on the owner there than a page holds), `unplanned` (the first plan fails), `problem` (the
/// first plan can't run),
/// `many` (more projects on both Macs than are seen at a glance, one of them without a checkout),
/// `long` (T12's background is as an agent writes it, and T13's comes down to a few points),
/// `mute` (the phone may not listen), `unseen` (nor use the camera), `copied` (a picture was copied), `picks` (iOS's own
/// pickers and clipboard are asked), `tapped-T12` (the contract's push about T12 was tapped, or `tapped-idle` for the
/// first one of that kind).
Future<Opened?> standInLaunch(Phone phone) async {
  final place = phone.arguments.indexOf('--stand-in'), folder = phone.fixtures;
  if (place < 0 || folder == null) return null;
  final words = phone.arguments.skip(place + 1).toSet();
  return standIn(words, Fixtures(folder), drafts: words.contains('picks') ? phone.drafts : null);
}

/// `drafts` is where iOS's own pickers put what's picked, when they're asked.
Future<Opened> standIn(Set<String> words, Fixtures fixtures, {Directory? drafts}) async {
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
    // The contract's one is of a goal that's planned here only once it's sent.
    mac.answers['${Call.base}/phone/goal-plans'] = {'items': <Json>[], 'total': 0, 'next': null};
  }
  NewWork(all.first, failsToPlan: words.contains('unplanned'), hasProblem: words.contains('problem'));
  if (words.contains('busy')) {
    Busy(all.first, asksToStop: words.contains('asks'), isFlooded: words.contains('flooded'));
  }
  if (words.contains('many')) {
    for (final (place, mac) in all.indexed) {
      final items = [
        for (final name in _projects[place]) {'name': name, 'can_run': name != 'field-notes', 'releases': false},
      ];
      mac.answers['${Call.base}/phone/projects'] = {'items': items, 'total': items.length, 'next': null};
    }
  }
  if (words.contains('long')) all.first.change('/phone/needs', _writeAtLength);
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
  final picker = drafts != null
      ? const PhonePicker()
      : StandInPicker(has: words.contains('copied') ? Copied.picture : null, cameraIsOff: words.contains('unseen'));
  final world = standInWorld(
    all,
    folder: folder,
    surroundings: surroundings,
    listener: listener,
    picker: picker,
    drafts: drafts,
  );
  final macs = Macs(world);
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
  final now = mac.itsNow, next = DateTime(now.year, now.month, now.day + 1);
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

const _told =
    'Build 5 (0.1.0) is VALID on TestFlight: 4 was refused for missing contacts/calendar purpose strings, added in Info.plist on '
    'this branch; package and no-port checks passed. Simulator paired with both throwaway boards; new task sent from the app, '
    'run to done and shown live on both. A release was cut in the throwaway project, and the phone followed it to the end.\n\n'
    'Next: show that an unsigned, a replayed, an unlisted and a removed phone’s request are refused.';

void _writeAtLength(Json fields) {
  fields['items'] = listOf(
    fields['items'],
    (item) => switch (item['ref']) {
      'T12' => {...item, 'background': _told},
      'T13' => {
        ...item,
        'background': List.filled(4, _told).join('\n\n'),
        'gist': [
          'Build 5 (0.1.0) is on TestFlight.',
          'Build 4 was refused: it didn’t say why it names contacts and calendars.',
          'Refused requests are checked next.',
        ],
      },
      _ => item,
    },
  );
}
