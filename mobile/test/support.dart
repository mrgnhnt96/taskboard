import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/connect/addresses.dart';
import 'package:taskboard_phone/connect/pace.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/stand_in/fixtures.dart';
import 'package:taskboard_phone/stand_in/listener.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/picker.dart';
import 'package:taskboard_phone/stand_in/surroundings.dart';
import 'package:taskboard_phone/store/mac_store.dart';
import 'package:taskboard_phone/store/macs.dart';
import 'package:taskboard_phone/store/world.dart';

final fixtures = Fixtures(Directory('../docs/phone-api'));

/// Waits for something to become true.
Future<void> eventually(bool Function() isTrue, [String what = 'it']) async {
  final since = Stopwatch()..start();
  while (!isTrue()) {
    if (since.elapsed > const Duration(seconds: 10)) fail('$what never happened');
    await Future<void>.delayed(const Duration(milliseconds: 5));
  }
}

/// Long enough for something to happen that shouldn't.
Future<void> aWhile([int milliseconds = 60]) => Future<void>.delayed(Duration(milliseconds: milliseconds));

/// The waits of a test.
const quick = Pace(
  localFirst: Duration(milliseconds: 50),
  look: Duration(milliseconds: 300),
  answer: Duration(seconds: 1),
  retries: [Duration(milliseconds: 20), Duration(milliseconds: 40)],
  pairing: Duration(milliseconds: 600),
  reread: Duration(milliseconds: 10),
);

/// A folder that's gone after the test.
Directory temporaryFolder() {
  final folder = Directory.systemTemp.createTempSync('phone-test');
  addTearDown(() => folder.deleteSync(recursive: true));
  return folder;
}

/// A phone paired with one stand-in Mac.
class Setup {
  Setup({StandInMac? mac, StandInSurroundings? around, this.addresses, StandInListener? listener, StandInPicker? picker})
    : mac = mac ?? StandInMac(fixtures),
      around = around ?? StandInSurroundings() {
    world = standInWorld(
      [this.mac],
      folder: folder,
      surroundings: this.around,
      pace: quick,
      listener: listener,
      picker: picker,
    );
    macs = Macs(world);
    addTearDown(macs.background);
  }

  final StandInMac mac;
  final StandInSurroundings around;

  /// What the phone has saved of it, when that isn't both.
  final Addresses? addresses;
  final folder = temporaryFolder();
  late final World world;
  late final Macs macs;

  MacStore get store => macs.all.single;

  Future<MacStore> add() async => await macs.add(mac.record.copyWith(addresses: addresses), await world.keys.make());

  /// Opens the app and waits until it follows the Mac.
  Future<MacStore> connect() async {
    if (macs.all.isEmpty) await add();
    macs.foreground();
    await eventually(() => store.isConnected && store.mac != null, 'connecting');
    return store;
  }

  /// How often it was asked for something.
  int count(String method, String path) => mac.askedFor(method, path).length;
}

final moved = Uri.parse('https://192.168.1.77:8443');
final onlyLocal = Addresses(local: StandInMac.local);

/// A row as the Mac would say it changed.
Json changed(Row row, Json fields) => {...row.json, ...fields};
