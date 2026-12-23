import 'dart:convert';
import 'dart:io';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/connect/addresses.dart';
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
    ),
    SavedMac(
      id: 'ZXhhbXBsZS1tYWMtaWQtMg',
      name: 'MacBook',
      phone: const SavedPhone(id: 'p2', name: 'iPhone'),
      cert: null,
      addresses: Addresses(local: Uri.parse('http://localhost:7530')),
      removed: true,
    ),
  ];

  final file = File('test/saved/macs.json').readAsBytesSync();

  test('reads the list Swift reads', () => expect(SavedMac.decode(file), macs));
  test('writes it byte for byte the same', () => expect(utf8.decode(SavedMac.encode(macs)), utf8.decode(file)));
  test('gets by with a list it can’t read', () => expect(SavedMac.decode(utf8.encode('{')), isEmpty));
}
