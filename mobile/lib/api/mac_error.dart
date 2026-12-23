import 'dart:convert';

import 'package:flutter/foundation.dart';

import '../connect/wire.dart';
import '../models/json.dart';

/// Why something asked of a Mac didn't happen, or may not have.
sealed class MacError implements Exception {}

enum Trouble implements MacError {
  /// The connection dropped after sending, so the Mac may have done it. Trying again with the same action is safe:
  /// the Mac does each `request_id` once.
  lost,

  /// The owner closed the Face ID prompt.
  faceCancelled,

  /// This phone's keys for the Mac are gone, or its enrolled faces changed: pair again.
  pairAgain,

  /// Face ID is locked, or the owner doesn't let the app use it.
  faceUnavailable,

  /// The keys can't be read now, as while the phone is locked.
  locked,

  /// The answer came from another Mac, or can't be read.
  unreadable,
}

/// No address answered. Nothing was sent.
@immutable
class Unreachable implements MacError {
  const Unreachable(this.why);

  final WhyNot why;

  @override
  bool operator ==(Object other) => other is Unreachable && other.why == why;

  @override
  int get hashCode => why.hashCode;

  @override
  String toString() => 'Unreachable(${why.name})';
}

/// Why a Mac can't be reached, as docs/PHONE-API.md tells them apart.
enum WhyNot {
  /// The phone isn't on a local network, and the Mac has no Tailscale address.
  away,

  /// iOS doesn't let the app look on the local network.
  noPermission,

  /// The Mac isn't on this network.
  notFound,

  /// Neither the local network nor Tailscale got an answer.
  noAnswer,
}

enum RefusalCode {
  badRequest,
  unsigned,
  unpaired,
  badSignature,
  clock,
  replayed,
  needsFaceId,
  softwareKey,
  badCode,
  notAllowed,
  notListed,
  notFound,
  wrongMethod,
  alreadyHandled,
  backlogMatch,
  requestIdReused,
  conflict,
  tooBig,
  oldApp,
  oldMac,
  slowDown,
  failed,
  unavailable,

  /// Go by `status`.
  unknown,
}

/// The Mac said no.
class Refused implements MacError {
  const Refused({
    required this.status,
    required this.code,
    this.text = '',
    this.matches = const [],
    this.wait,
    this.now,
  });

  factory Refused.from(Answer answer) {
    Json body;
    try {
      body = jsonDecode(utf8.decode(answer.body)) as Json;
    } on Object {
      body = const {};
    }
    final seconds = int.tryParse(answer.header('Retry-After') ?? '');
    final (now, text, matches) = (body['now'], body['error'], body['matches']);
    return Refused(
      status: answer.status,
      code: wordOf(RefusalCode.values, body['code'], RefusalCode.unknown),
      text: text is String ? text : '',
      matches: [
        if (matches is List)
          for (final match in matches)
            if (match case {'ref': final String ref, 'title': final String title}) (ref: ref, title: title),
      ],
      wait: seconds == null ? null : Duration(seconds: seconds < 0 ? 0 : seconds),
      now: now is int ? now : null,
    );
  }

  final int status;
  final RefusalCode code;

  /// The Mac's own words, for the owner.
  final String text;
  final List<({String ref, String title})> matches;

  /// How long to leave the Mac alone.
  final Duration? wait;

  /// The Mac's clock in milliseconds, when this phone's is off.
  final int? now;

  @override
  String toString() => 'Refused($status ${code.name}: $text)';
}
