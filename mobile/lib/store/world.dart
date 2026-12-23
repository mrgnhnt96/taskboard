import '../connect/pace.dart';
import '../connect/surroundings.dart';
import '../connect/wire.dart';
import '../native/keys.dart';
import '../native/network.dart';
import '../native/phone.dart';
import '../sign/keys.dart';
import 'files.dart';

/// What the app stands on: the network, the keys and the files. The stand-in Mac and the tests bring their own.
class World {
  const World({
    required this.keys,
    required this.surroundings,
    required this.wire,
    required this.records,
    required this.copies,
    required this.opened,
    this.pace = const Pace(),
  });

  World.phone(Phone phone)
    : keys = PhoneKeys(),
      surroundings = PhoneSurroundings(),
      wire = HttpWire.new,
      records = Files(phone.records),
      copies = Files(phone.copies),
      opened = Files(phone.opened),
      pace = const Pace();

  final KeyStore keys;
  final Surroundings surroundings;

  /// Takes the fingerprint of the certificate to pin.
  final Wire Function(String? cert) wire;

  /// The list of Macs. Losing it means pairing again.
  final Files records;

  /// What was last shown. iOS may clear it when space runs short.
  final Files copies;

  /// An attached file, while it's shown.
  final Files opened;
  final Pace pace;
}
