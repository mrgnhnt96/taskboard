import 'dart:io';

import 'package:flutter/services.dart';

/// What Swift says of the phone when the app starts.
class Phone {
  static const _channel = MethodChannel('com.mrgnhnt.taskboard/phone');

  /// This app's own page in Settings.
  static const settings = 'app-settings:';

  /// Its notifications there.
  static const notificationSettings = 'app-settings:notifications';

  Phone._(Map<String, Object?> started)
    : name = started['name']! as String,
      model = started['model']! as String,
      records = Directory(started['records']! as String),
      drafts = Directory(started['drafts']! as String),
      copies = Directory(started['copies']! as String),
      opened = Directory(started['opened']! as String),
      shared = Directory(started['shared']! as String),
      arguments = [...?(started['arguments'] as List<Object?>?)?.cast<String>()],
      fixtures = switch (started['fixtures']) {
        final String path => Directory(path),
        _ => null,
      };

  static Future<Phone> start() async => Phone._(
    (await _channel.invokeMapMethod<String, Object?>('start'))!,
  );

  /// Leaves the app for Settings, the App Store or a browser.
  static Future<void> open(String link) => _channel.invokeMethod('open', link);

  /// Shows an attached file over the app, and answers once it's closed. False when it can't be shown.
  static Future<bool> show(Uint8List data, {required String title, required String mime}) async =>
      await _channel.invokeMethod<bool>('show', {'data': data, 'title': title, 'mime': mime}) ?? false;

  final String name;

  /// As in `iPhone18,1`.
  final String model;

  /// The list of Macs. Losing it means pairing again.
  final Directory records;

  /// What's been written and not sent. There's no other copy of it.
  final Directory drafts;

  /// What was last shown. iOS may clear it when space runs short.
  final Directory copies;

  /// An attached file, while it's shown.
  final Directory opened;

  /// What notifications show of each Mac. It can be read while the phone is locked.
  final Directory shared;

  /// How it was launched, and the contract's fixtures: a debug build on a simulator only.
  final List<String> arguments;
  final Directory? fixtures;
}
