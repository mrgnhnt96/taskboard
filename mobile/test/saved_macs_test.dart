import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/connect/addresses.dart';
import 'package:taskboard_phone/store/mac_face.dart';
import 'package:taskboard_phone/store/saved_mac.dart';

/// The list of Macs is read by Swift too. `ios/RunnerTests/SavedMacsTests.swift` reads and writes the same file.
void main() {
  final macs = [
    SavedMac(
      id: 'ZXhhbXBsZS1tYWMtaWQtMQ',
      name: "Morgan's Mac Studio",
      phone: const SavedPhone(id: 'p7', name: 'Morgan’s iPhone'),
      cert: '3q2-7wABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhs',
      addresses: Addresses(
        local: Uri.parse('https://192.168.1.20:7529'),
        away: Uri.parse('https://studio.tail1234.ts.net'),
      ),
      heard: DateTime.utc(2026, 12, 20, 16, 5, 9),
      nickname: 'Work',
      picture: const EmojiPicture('💼'),
    ),
    SavedMac(
      id: 'ZXhhbXBsZS1tYWMtaWQtMg',
      name: 'MacBook',
      phone: const SavedPhone(id: 'p2', name: 'iPhone'),
      cert: null,
      addresses: Addresses(local: Uri.parse('http://localhost:7530')),
      removed: true,
      picture: const PhotoPicture('photos/1.jpg'),
    ),
    SavedMac(
      id: 'ZXhhbXBsZS1tYWMtaWQtMw',
      name: 'Mac mini',
      phone: const SavedPhone(id: 'p1', name: 'iPhone'),
      cert: '3q2-7wABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhs',
      addresses: Addresses(local: Uri.parse('https://192.168.1.30:7529')),
    ),
  ];

  final file = File('test/saved/macs.json').readAsBytesSync();

  test('reads the list Swift reads', () => expect(SavedMac.decode(file), macs));
  test('writes it byte for byte the same', () => expect(utf8.decode(SavedMac.encode(macs)), utf8.decode(file)));
  test('gets by with a list it can’t read', () => expect(SavedMac.decode(utf8.encode('{')), isEmpty));

  test('writes what notifications show as Swift reads it', () {
    final faces = [
      MacFace(id: macs[0].id, name: 'Work', picture: const EmojiPicture('💼')),
      MacFace(id: macs[1].id, name: 'MacBook', picture: const PhotoPicture('photos/1.jpg')),
      MacFace(id: macs[2].id),
    ];
    expect(utf8.decode(MacFace.encode(faces)), File('test/saved/faces.json').readAsStringSync());
  });

  group('a notification calls a Mac', () {
    String? name(String? nickname, {String own = 'Studio', bool hasPicture = false, List<String> others = const []}) =>
        MacFace.nameFor(nickname: nickname, own: own, hasPicture: hasPicture, others: others);

    test('nothing while it’s the only one, unless it has a nickname or picture', () {
      expect(name(null), isNull);
      expect(name('Work'), 'Work');
      expect(name(null, hasPicture: true), 'Studio');
    });
    test('by its nickname, or else its own name', () {
      expect(name('Work', others: ['Home']), 'Work');
      expect(name(null, others: ['Home']), 'Studio');
    });
    test('by its own name when another is called the same', () => expect(name('Work', others: ['work ']), 'Studio'));
    test('at most 20 characters', () {
      expect(name(null, own: "Morgan's Mac Studio Ultra", others: ['Home']), "Morgan's Mac Studio…");
      expect(name('12345678901234567890'), '12345678901234567890');
      expect(name('👩‍👩‍👧' * 20), '👩‍👩‍👧' * 20);
    });
  });
}
