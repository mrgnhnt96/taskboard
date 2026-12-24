import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../connect/addresses.dart';
import '../models/json.dart';
import 'mac_face.dart';

/// A Mac this phone is connected to. Its keys are in the keychain, under its id.
///
/// The app's Swift side reads the same list, so what's written here has to stay as `MacList.swift` reads it. The
/// tests of both sides read `test/saved/macs.json`.
@immutable
class SavedMac {
  const SavedMac({
    required this.id,
    required this.name,
    required this.phone,
    required this.cert,
    required this.addresses,
    this.removed = false,
    this.heard,
    this.nickname,
    this.picture,
  });

  SavedMac.from(Json json)
    : id = json['id']! as String,
      name = json['name']! as String,
      phone = SavedPhone.from(json['phone']! as Json),
      cert = json['cert'] as String?,
      addresses = Addresses.from(json['addresses']! as Json),
      removed = json['removed']! as bool,
      heard = maybeDate(json['heard']),
      nickname = json['nickname'] as String?,
      picture = MacPicture.from(json['picture']);

  final String id;

  /// What the Mac calls itself.
  final String name;
  final SavedPhone phone;

  /// The fingerprint of its certificate. Null only for a debug build's plain localhost address.
  final String? cert;
  final Addresses addresses;

  /// The Mac removed this phone. It stays listed so it can be connected again.
  final bool removed;

  /// When the Mac was last connected, so what's shown can say how old it is.
  final DateTime? heard;

  /// What the owner calls it on this phone, and the picture they gave it. The Mac isn't told.
  final String? nickname;
  final MacPicture? picture;

  SavedMac copyWith({String? name, Addresses? addresses, bool? removed, DateTime? heard}) => SavedMac(
    id: id,
    name: name ?? this.name,
    phone: phone,
    cert: cert,
    addresses: addresses ?? this.addresses,
    removed: removed ?? this.removed,
    heard: heard ?? this.heard,
    nickname: nickname,
    picture: picture,
  );

  /// Null takes either away.
  SavedMac withFace(String? nickname, MacPicture? picture) => SavedMac(
    id: id,
    name: name,
    phone: phone,
    cert: cert,
    addresses: addresses,
    removed: removed,
    heard: heard,
    nickname: nickname,
    picture: picture,
  );

  /// Its keys are in alphabetical order, as the Swift side writes them.
  Json toJson() => {
    'addresses': addresses.toJson(),
    'cert': ?cert,
    if (heard case final heard?) 'heard': '${heard.toUtc().toIso8601String().split('.').first}Z',
    'id': id,
    'name': name,
    'nickname': ?nickname,
    'phone': phone.toJson(),
    'picture': ?picture?.toJson(),
    'removed': removed,
  };

  static List<int> encode(Iterable<SavedMac> all) => utf8.encode(jsonEncode([for (final mac in all) mac.toJson()]));

  /// Empty when it isn't a list of Macs.
  static List<SavedMac> decode(List<int> data) {
    try {
      return listOf(jsonDecode(utf8.decode(data)), SavedMac.from);
    } on Object {
      return const [];
    }
  }

  @override
  bool operator ==(Object other) =>
      other is SavedMac &&
      other.id == id &&
      other.name == name &&
      other.phone == phone &&
      other.cert == cert &&
      other.addresses == addresses &&
      other.removed == removed &&
      other.heard == heard &&
      other.nickname == nickname &&
      other.picture == picture;

  @override
  int get hashCode => Object.hash(id, name, phone, cert, addresses, removed, heard, nickname, picture);

  @override
  String toString() => 'SavedMac${toJson()}';
}

@immutable
class SavedPhone {
  const SavedPhone({required this.id, required this.name});

  SavedPhone.from(Json json) : id = json['id']! as String, name = json['name']! as String;

  /// The Mac's id for this phone.
  final String id;
  final String name;

  Json toJson() => {'id': id, 'name': name};

  @override
  bool operator ==(Object other) => other is SavedPhone && other.id == id && other.name == name;

  @override
  int get hashCode => Object.hash(id, name);
}
