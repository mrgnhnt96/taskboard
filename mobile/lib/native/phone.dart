import 'dart:io';

import 'package:flutter/services.dart';

/// What Swift says of the phone when the app starts.
class Phone {
  Phone._(Map<String, Object?> started)
    : name = started['name']! as String,
      model = started['model']! as String,
      records = Directory(started['records']! as String),
      copies = Directory(started['copies']! as String),
      opened = Directory(started['opened']! as String),
      arguments = [...?(started['arguments'] as List<Object?>?)?.cast<String>()],
      fixtures = switch (started['fixtures']) {
        final String path => Directory(path),
        _ => null,
      };

  static Future<Phone> start() async => Phone._(
    (await const MethodChannel('com.mrgnhnt.taskboard/phone').invokeMapMethod<String, Object?>('start'))!,
  );

  final String name;

  /// As in `iPhone18,1`.
  final String model;

  /// The list of Macs. Losing it means pairing again.
  final Directory records;

  /// What was last shown. iOS may clear it when space runs short.
  final Directory copies;

  /// An attached file, while it's shown.
  final Directory opened;

  /// How it was launched, and the contract's fixtures: a debug build on a simulator only.
  final List<String> arguments;
  final Directory? fixtures;
}
