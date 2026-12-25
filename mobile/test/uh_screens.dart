import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:taskboard_phone/alerts/alert.dart';
import 'package:taskboard_phone/connect/addresses.dart';
import 'package:taskboard_phone/connect/mac_link.dart';
import 'package:taskboard_phone/connect/pace.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/frame/lost.dart';
import 'package:taskboard_phone/frame/macs_sheet.dart';
import 'package:taskboard_phone/macs/alert_choices.dart';
import 'package:taskboard_phone/parts/sheet.dart';
import 'package:taskboard_phone/screens/macs/three_page.dart';
import 'package:taskboard_phone/stand_in/alerts.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/store/mac_face.dart';
import 'package:taskboard_phone/store/mac_store.dart';
import 'package:taskboard_phone/store/macs.dart';
import 'package:taskboard_phone/theme/palette.dart';

import 'support.dart';

/// The screens of `design/phone/mac-access` with its sample data, for ultrahand's check of a build against its spec.
/// Null for what this app has no screen or state for. `themeMode` is Flutter's own, which isn't material_ui's.
Future<Widget?> uhScreen(String screen, String state, Enum themeMode) async {
  if (!const {'macs', 'mac', 'three'}.contains(screen)) return null;
  final samples = switch (state) {
    'default' || 'mac-down' || 'looking' || 'muted' => [_work, _home],
    'one-mac' => [_work.plain],
    'five' => [_work, _home, _build, _loft, _lab],
    _ => null,
  };
  if (samples == null) return null;
  // The Macs answer in real time, and so none of their timers are the test's.
  final frame = await TestWidgetsFlutterBinding.instance.runAsync(() async {
    await _fonts;
    return _open(samples, state);
  });
  if (frame == null) return null;
  final about = frame.macs.all[state == 'mac-down' || state == 'looking' ? 1 : 0];
  final brightness = themeMode.name == 'dark' ? Brightness.dark : Brightness.light;
  return MaterialApp(
    debugShowCheckedModeBanner: false,
    theme: ThemeData(brightness: brightness, fontFamily: 'Atkinson Hyperlegible Next'),
    // The app's colors follow the phone's setting.
    builder: (context, pages) => MediaQuery(
      data: MediaQuery.of(context).copyWith(platformBrightness: brightness),
      child: FrameScope(frame: frame, child: pages!),
    ),
    // The app names a sheet `sheet-<id>` and a page `page-<id>`, where the spec has the screen's id alone.
    home: switch (screen) {
      'macs' => _Opens((_) => Semantics(identifier: screen, child: const MacsSheet())),
      'mac' => _Opens((_) => Semantics(identifier: screen, child: MacsSheet(mac: about))),
      _ => Semantics(identifier: screen, child: Builder(builder: const ThreePlace().page)),
    },
  );
}

/// Without it each letter is as wide as it's high, and the pages measure far too long.
final Future<void> _fonts = () {
  final loader = FontLoader('Atkinson Hyperlegible Next');
  for (final weight in const ['Regular', 'Medium', 'Bold']) {
    final bytes = File('fonts/AtkinsonHyperlegibleNext-$weight.ttf').readAsBytesSync();
    loader.addFont(Future.value(ByteData.sublistView(bytes)));
  }
  return loader.load();
}();

/// A Mac of the design.
class _Sample {
  const _Sample(
    this.id,
    this.own, {
    this.nickname,
    this.emoji,
    this.hasPhoto = false,
    required this.agents,
    required this.goals,
    required this.used,
    required this.alerts,
    this.hasAway = true,
  });

  final String id;
  final String own;
  final String? nickname;
  final String? emoji;
  final bool hasPhoto;
  final int agents;
  final int goals;
  final (int, int) used;

  /// How many of the five kinds are on, from the first.
  final int alerts;
  final bool hasAway;

  _Sample get plain => _Sample(id, own, agents: agents, goals: goals, used: used, alerts: alerts, hasAway: hasAway);
}

const _work = _Sample('mac_work', 'MacBook Pro', nickname: 'Work', emoji: '💼', agents: 4, goals: 3, used: (42, 61), alerts: 5);
const _home = _Sample(
  'mac_home',
  'Mac Studio',
  nickname: 'Personal',
  hasPhoto: true,
  agents: 2,
  goals: 1,
  used: (12, 34),
  alerts: 3,
  hasAway: false,
);
const _build = _Sample('mac_build', 'Mac mini', nickname: 'Build Mac', emoji: '🛠️', agents: 6, goals: 2, used: (86, 71), alerts: 4);
const _loft = _Sample('mac_loft', 'Morgan’s 16-inch MacBook Pro (Engineering)', agents: 0, goals: 0, used: (0, 8), alerts: 5);
const _lab = _Sample('mac_lab', 'MacBook Air', nickname: 'Testing', emoji: '🧪', agents: 1, goals: 1, used: (23, 40), alerts: 0);

/// One that's lost is looked for once, and not again while the screen is measured.
const _pace = Pace(
  localFirst: Duration(milliseconds: 20),
  look: Duration(milliseconds: 50),
  answer: Duration(minutes: 10),
  retries: [Duration(milliseconds: 20), Duration(minutes: 10)],
  reread: Duration(milliseconds: 10),
);

Future<Frame> _open(List<_Sample> samples, String state) async {
  final standIns = [for (final sample in samples) _standIn(sample)];
  final macs = Macs(standInWorld(standIns, folder: temporaryFolder(), pace: _pace));
  for (final (place, sample) in samples.indexed) {
    final mac = standIns[place];
    if (state == 'looking' && sample == _home) mac.silentAt = mac.answersAt;
    final store = await macs.add(
      mac.record.copyWith(addresses: Addresses(local: StandInMac.local, away: sample.hasAway ? StandInMac.away : null)),
      await macs.world.keys.make(),
    );
    final picture = switch (sample) {
      _Sample(hasPhoto: true) => macs.keepPhoto(base64Decode(_photo)),
      _Sample(:final emoji?) => EmojiPicture(emoji),
      _ => null,
    };
    store.setFace(sample.nickname, picture);
  }
  macs.foreground();
  for (final (place, store) in macs.all.indexed) {
    if (standIns[place].silentAt.isNotEmpty) {
      await eventually(() => store.state is Looking, 'looking');
      continue;
    }
    await eventually(() => store.isConnected && store.mac != null, 'connecting');
    await _readAlerts(store);
  }
  if (state == 'mac-down') {
    standIns[1]
      ..answersAt = {}
      ..drop();
    await eventually(() => macs.all[1].isGone && macs.all[1].state is CantReach, 'losing it');
  }
  final frame = Frame(
    macs,
    phoneName: 'iPhone',
    model: 'iPhone18,1',
    alerts: StandInAlerts(allows: state == 'muted' ? AlertPermission.refused : AlertPermission.allowed),
  );
  await frame.notifications.check();
  return frame;
}

/// The page then opens with what's on.
Future<void> _readAlerts(MacStore mac) async {
  final alerts = AlertChoices(mac);
  await eventually(() => alerts.isKnown, 'reading the alerts');
  alerts.dispose();
}

StandInMac _standIn(_Sample sample) {
  final mac = StandInMac(fixtures, id: sample.id, name: sample.own), now = DateTime.now();
  final tonight = DateTime(now.year, now.month, now.day, 23, 20);
  final friday = DateTime(now.year, now.month, now.day + (DateTime.friday - now.weekday - 1) % 7 + 1, 9);
  mac
    ..change('/phone/mac', (fields) {
      final clock = mac.itsNow, opens = DateTime.utc(clock.year, clock.month, clock.day + 1, 8);
      fields
        ..['name'] = sample.own
        ..['running'] = {'goals': sample.goals, 'tasks': sample.agents}
        ..['hours'] = {
          'on': true,
          'open': false,
          'span': '8:00 AM to 5:00 PM, weekdays',
          'today_until': null,
          'next_open': opens.toIso8601String().substring(0, 16),
        }
        ..['usage'] = [
          _limit('five_hour', '5h', sample.used.$1, tonight),
          _limit('seven_day', '7d', sample.used.$2, friday),
        ];
      if (!sample.hasAway) fields['away_url'] = null;
    })
    ..change('/phone/me', (fields) {
      const kinds = ['question', 'approve', 'broken', 'idle', 'finished'];
      fields['alerts'] = {for (final (place, kind) in kinds.indexed) kind: place < sample.alerts};
    });
  return mac;
}

Map<String, Object?> _limit(String key, String label, int used, DateTime resets) => {
  'key': key,
  'label': label,
  'pct': used,
  'resets_at': resets.toUtc().toIso8601String(),
};

/// A dot, for a photo.
const _photo =
    'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';

/// A page with a sheet open over it.
class _Opens extends StatefulWidget {
  const _Opens(this.sheet);

  final WidgetBuilder sheet;

  @override
  State<_Opens> createState() => _OpensState();
}

class _OpensState extends State<_Opens> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) => openSheet<void>(context, widget.sheet).ignore());
  }

  @override
  Widget build(BuildContext context) => ColoredBox(color: Palette.of(context).surface);
}
