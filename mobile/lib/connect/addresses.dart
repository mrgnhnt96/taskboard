import 'package:flutter/foundation.dart';

import '../models/json.dart';

/// Where a Mac may be. Kept up to date from what the Mac says of itself.
@immutable
class Addresses {
  const Addresses({this.local, this.away});

  Addresses.from(Json json) : local = _address(json['local']), away = _address(json['away']);

  static Uri? _address(Object? text) => text == null ? null : Uri.parse(text as String);

  final Uri? local;
  final Uri? away;

  Json toJson() => {
    if (away != null) 'away': '$away',
    if (local != null) 'local': '$local',
  };

  @override
  bool operator ==(Object other) => other is Addresses && other.local == local && other.away == away;

  @override
  int get hashCode => Object.hash(local, away);
}
