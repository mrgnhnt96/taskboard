import 'dart:async';
import 'dart:io';

import 'package:clock/clock.dart';
import 'package:flutter/services.dart';

import '../connect/addresses.dart';
import '../connect/surroundings.dart';
import '../native/phone.dart';
import '../start/opened.dart';
import '../store/macs.dart';
import 'fixtures.dart';
import 'mac.dart';
import 'surroundings.dart';

const _code = 'tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE';

/// Opens the app on stand-in Macs, to look at a screen without a real one: `--stand-in`, then any of `one` (a single
/// Mac), `new` (the first one is being connected), `down` (the last Mac doesn't answer), `offline` (none do), `away`
/// (another network), `denied` (no local network permission), `lost` (they stop answering after 8 seconds),
/// `sideways` (the phone is turned).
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
  final world = standInWorld(all, folder: folder, surroundings: surroundings), macs = Macs(world);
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
  return Opened(macs, phoneName: 'iPhone', model: 'iPhone18,1', link: link);
}
