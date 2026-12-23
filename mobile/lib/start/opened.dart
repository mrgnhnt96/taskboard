import 'package:flutter/foundation.dart';

import '../native/phone.dart';
import '../stand_in/launch.dart';
import '../store/macs.dart';
import '../store/world.dart';

/// What the app has once Swift has said where its files are.
class Opened {
  const Opened(this.macs, {required this.phoneName, required this.model, this.link});

  static Future<Opened> onThisPhone() async {
    final phone = await Phone.start();
    if (kDebugMode) {
      if (await standInLaunch(phone) case final opened?) return opened;
    }
    return Opened(Macs(World.phone(phone)), phoneName: phone.name, model: phone.model);
  }

  final Macs macs;
  final String phoneName;

  /// As in `iPhone18,1`.
  final String model;

  /// A pairing link to start with.
  final String? link;
}
