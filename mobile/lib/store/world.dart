import '../compose/listener.dart';
import '../compose/picker.dart';
import '../connect/pace.dart';
import '../connect/surroundings.dart';
import '../connect/wire.dart';
import '../native/keys.dart';
import '../native/listen.dart';
import '../native/network.dart';
import '../native/phone.dart';
import '../native/pick.dart';
import '../sign/keys.dart';
import 'files.dart';

/// What the app stands on: the network, the keys and the files. The stand-in Mac and the tests bring their own.
class World {
  const World({
    required this.keys,
    required this.surroundings,
    required this.wire,
    required this.records,
    required this.drafts,
    required this.copies,
    required this.opened,
    required this.shared,
    required this.listener,
    required this.picker,
    this.pace = const Pace(),
  });

  World.phone(Phone phone)
    : keys = PhoneKeys(),
      surroundings = PhoneSurroundings(),
      wire = HttpWire.new,
      records = Files(phone.records),
      drafts = Files(phone.drafts),
      copies = Files(phone.copies),
      opened = Files(phone.opened),
      shared = Files(phone.shared),
      listener = PhoneListener(),
      picker = const PhonePicker(),
      pace = const Pace();

  final KeyStore keys;
  final Surroundings surroundings;

  /// Takes the fingerprint of the certificate to pin.
  final Wire Function(String? cert) wire;

  /// The list of Macs. Losing it means pairing again.
  final Files records;

  /// What's been written and not sent. There's no other copy of it.
  final Files drafts;

  /// What was last shown. iOS may clear it when space runs short.
  final Files copies;

  /// An attached file, while it's shown.
  final Files opened;

  /// What notifications show of each Mac. It can be read while the phone is locked.
  final Files shared;

  /// Turns speech into words, for one form at a time.
  final Listener listener;

  /// Asks for pictures and files. It puts them among the drafts.
  final Picker picker;
  final Pace pace;
}
