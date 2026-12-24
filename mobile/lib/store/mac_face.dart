import 'dart:convert';

import 'package:flutter/widgets.dart' show StringCharacters, immutable;

import '../models/json.dart';

/// What the owner picked to tell a Mac by.
@immutable
sealed class MacPicture {
  const MacPicture();

  /// Null for none, and for one a later version of the app made.
  static MacPicture? from(Object? json) => switch (json) {
    {'emoji': final String emoji} => EmojiPicture(emoji),
    {'photo': final String file} => PhotoPicture(file),
    _ => null,
  };

  Json toJson();
}

class EmojiPicture extends MacPicture {
  const EmojiPicture(this.emoji);

  final String emoji;

  @override
  Json toJson() => {'emoji': emoji};

  @override
  bool operator ==(Object other) => other is EmojiPicture && other.emoji == emoji;

  @override
  int get hashCode => emoji.hashCode;
}

class PhotoPicture extends MacPicture {
  const PhotoPicture(this.file);

  /// Its name in the folder shared with the notification extension.
  final String file;

  @override
  Json toJson() => {'photo': file};

  @override
  bool operator ==(Object other) => other is PhotoPicture && other.file == file;

  @override
  int get hashCode => file.hashCode;
}

/// How a Mac is shown in notifications, for `ios/Shared/Alerts/MacFace.swift`. It's all that leaves the app's own
/// folder, because that file can be read while the phone is locked. The tests of both sides read
/// `test/saved/faces.json`.
@immutable
class MacFace {
  const MacFace({required this.id, this.name, this.picture});

  /// The longest nickname, and the longest name in a notification.
  static const most = 20;

  final String id;

  /// Null when there's no other Mac to tell it from.
  final String? name;
  final MacPicture? picture;

  /// What a notification calls a Mac. `others` is what the other Macs are called in the app.
  static String? nameFor({required String? nickname, required String own, required bool hasPicture, required Iterable<String> others}) {
    if (others.isEmpty && nickname == null && !hasPicture) return null;
    final shown = nickname ?? own, name = others.any((other) => isSame(other, shown)) ? own : shown;
    final letters = name.characters;
    return letters.length > most ? '${letters.take(most - 1).toString().trim()}…' : name;
  }

  /// Whether two names look alike to the owner.
  static bool isSame(String one, String other) => one.trim().toLowerCase() == other.trim().toLowerCase();

  /// Its keys are in alphabetical order, as the Swift side writes them.
  Json toJson() => {'id': id, 'name': ?name, 'picture': ?picture?.toJson()};

  static List<int> encode(Iterable<MacFace> all) => utf8.encode(jsonEncode([for (final face in all) face.toJson()]));
}
