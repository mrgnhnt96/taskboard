import 'dart:convert';

import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/call.dart';
import '../api/mac_client.dart';
import '../api/mac_error.dart';
import '../models/json.dart';
import '../models/mac.dart';
import '../sign/keys.dart';
import '../sign/signer.dart';
import '../store/saved_mac.dart';
import 'address.dart';
import 'addresses.dart';
import 'event_lines.dart';
import 'pace.dart';
import 'pair_link.dart';
import 'surroundings.dart';
import 'turn.dart';
import 'wire.dart';

sealed class PairStep {
  const PairStep();
}

class PairConnecting extends PairStep {
  const PairConnecting();
}

/// Both screens show the same six digits, and the owner confirms them on the Mac.
class PairConfirm extends PairStep {
  const PairConfirm(this.check, this.until);

  final String check;
  final DateTime until;
}

class Paired extends PairStep {
  const Paired(this.mac);
  final Mac mac;
}

class PairFailed extends PairStep {
  const PairFailed(this.problem);
  final PairProblem problem;
}

enum PairTrouble {
  /// `why` tells the reason.
  unreachable,

  /// The Mac turned this phone down, or the code is no good. `code` and `text` are the Mac's.
  refused,

  /// The owner said no on the Mac.
  declined,
  expired,

  /// The Mac shows other digits than it should: something is between it and the phone.
  checkDiffers,
  faceCancelled,
  faceUnavailable,

  /// This phone couldn't make its keys.
  keys,
  lost,
}

@immutable
class PairProblem implements Exception {
  const PairProblem(this.kind, {this.text = '', this.code, this.why});

  final PairTrouble kind;

  /// The Mac's own words, for the owner.
  final String text;
  final RefusalCode? code;
  final WhyNot? why;

  @override
  bool operator ==(Object other) =>
      other is PairProblem && other.kind == kind && other.text == text && other.code == code && other.why == why;

  @override
  int get hashCode => Object.hash(kind, text, code, why);

  @override
  String toString() => 'PairProblem(${kind.name}, $text, ${code?.name}, ${why?.name})';
}

/// Connects this phone to a Mac from the link in the code on its screen.
class PairSession extends ChangeNotifier {
  PairSession(
    this.link, {
    required this._phoneName,
    required this._model,
    required this._keyStore,
    required this._wire,
    required this._surroundings,
    this._pace = const Pace(),
  });

  final PairLink link;
  final String _phoneName;
  final String _model;
  final KeyStore _keyStore;
  final Wire _wire;
  final Surroundings _surroundings;
  final Pace _pace;
  final _turn = Turn();

  PairStep _step = const PairConnecting();
  PairStep get step => _step;

  /// What to keep once it's paired.
  ({SavedMac saved, KeyPair keys})? made;

  void _become(PairStep step) {
    if (_turn.isOver) return;
    _step = step;
    notifyListeners();
  }

  /// Runs until it's paired or failed, or this is disposed of.
  Future<void> run() async {
    KeyPair? keys;
    final face = FacePrompt('Make a key that only your face unlocks');
    try {
      keys = await _makeKeys();
      final mac = await _pair(keys, face);
      if (mac != null) _become(Paired(mac));
    } on PairProblem catch (problem) {
      _become(PairFailed(problem));
    } finally {
      face.done();
      if (made == null) keys?.release();
    }
  }

  @override
  void dispose() {
    _turn.end();
    _wire.close();
    super.dispose();
  }

  Future<KeyPair> _makeKeys() async {
    try {
      return await _keyStore.make();
    } on KeyError {
      throw const PairProblem(PairTrouble.keys);
    }
  }

  /// Null when it was stopped.
  Future<Mac?> _pair(KeyPair keys, FacePrompt face) async {
    final client = MacClient(mac: link.mac, phone: Signer.pairing, keys: keys, wire: _wire);
    final call = Call(
      method: 'POST',
      target: Call.path(['phone', 'pair']),
      body: utf8.encode(jsonEncode(_body(keys))),
      face: true,
      headers: const {'Content-Type': 'application/json', 'Accept': 'text/event-stream'},
      timeout: _pace.silence,
    );
    final check = checkNumber(code: link.code, request: keys.request.point, face: keys.face.point);
    Uri? address;
    DateTime? until;

    while (!_turn.isOver) {
      try {
        final OpenAnswer answer;
        if (address != null) {
          answer = await client.open(call, at: address, face: face, until: _turn);
        } else {
          final first = await _firstAnswer(client, call, face);
          if (first == null) return null;
          (answer, address) = first;
        }
        final heard = await _listen(answer, check, keys, address, (time) => until = time);
        if (heard != null) return heard;
      } on WireError {
        // Until the Mac asked its owner, a lost connection says nothing about whether the code still works.
        if (until == null) address = null;
      } on MacError catch (error) {
        if (until == null || error != Trouble.lost) throw _problem(error);
      }
      if (until case final until? when until.isBefore(clock.now())) throw const PairProblem(PairTrouble.expired);
      await _turn.sleep(_pace.retries.first);
    }
    return null;
  }

  /// Tries the link's address and then the Mac's service. iOS asks for permission on the first try, and until the
  /// owner allows it nothing connects, so this goes on for a while.
  Future<(OpenAnswer, Uri)?> _firstAnswer(MacClient client, Call call, FacePrompt face) async {
    final since = Stopwatch()..start();
    while (!_turn.isOver) {
      Future<(OpenAnswer, Uri)?> ask(Uri address) async {
        try {
          return (await client.open(call, at: address, face: face, until: _turn), address);
        } on WireError {
          return null;
        }
      }

      if (await ask(link.url) case final answer?) return answer;
      final look = _turn.isOver ? null : await _find();
      if (look is Found && !_turn.isOver) {
        if (await ask(look.address) case final answer?) return answer;
      }
      if (_turn.isOver) return null;
      if (since.elapsed >= _pace.pairing) {
        throw PairProblem(PairTrouble.unreachable, why: look is Denied ? WhyNot.noPermission : WhyNot.notFound);
      }
      await _turn.sleep(_pace.retries.first);
    }
    return null;
  }

  Future<Look?> _find() async {
    final cert = link.cert;
    if (cert == null) return null;
    final looks = _turn.during(_surroundings.look(mac: link.mac, cert: cert));
    await for (final look in looks.timeout(_pace.look, onTimeout: (looks) => looks.close())) {
      return look;
    }
    return null;
  }

  /// Null when the connection dropped before the Mac's owner decided.
  Future<Mac?> _listen(
    OpenAnswer answer,
    String check,
    KeyPair keys,
    Uri address,
    void Function(DateTime) asked,
  ) async {
    final lines = EventLines();
    var isAsked = _step is PairConfirm;
    try {
      await for (final piece in _turn.during(answer.bytes)) {
        for (final RawEvent(:event, :data) in lines.read(piece)) {
          switch (event) {
            case 'waiting':
              final (:shown, :until) = _said(
                data,
                (json) => (shown: json['check']! as String, until: dateOf(json['expires_at'])),
              );
              if (shown != check) throw const PairProblem(PairTrouble.checkDiffers);
              isAsked = true;
              asked(until);
              _become(PairConfirm(check, until));
            case 'paired':
              final (:phone, :mac) = _said(
                data,
                (json) => (phone: SavedPhone.from(json['phone']! as Json), mac: Mac(json['mac']! as Json)),
              );
              if (mac.id != link.mac) throw const PairProblem(PairTrouble.checkDiffers);
              if (_turn.isOver) return null;
              made = (saved: _saved(mac, phone, address), keys: keys);
              return mac;
            case 'refused':
              final (:code, :text) = _said(
                data,
                (json) => (code: json['code']! as String, text: json['error']! as String),
              );
              throw PairProblem(code == 'expired' ? PairTrouble.expired : PairTrouble.declined, text: text);
          }
        }
      }
    } on PairProblem {
      rethrow;
    } on Exception {
      // It dropped.
    }
    if (!isAsked && !_turn.isOver) throw const PairProblem(PairTrouble.lost);
    return null;
  }

  SavedMac _saved(Mac mac, SavedPhone phone, Uri address) {
    final (local, away) = (mac.localUrl, mac.awayUrl);
    return SavedMac(
      id: link.mac,
      name: mac.name,
      phone: phone,
      cert: link.cert,
      addresses: Addresses(
        local: (local == null ? null : localAddress(local)) ?? address,
        away: away == null ? null : awayAddress(away),
      ),
    );
  }

  static T _said<T>(String data, T Function(Json) read) {
    try {
      return read(jsonDecode(data) as Json);
    } on Object {
      throw const PairProblem(PairTrouble.lost);
    }
  }

  static PairProblem _problem(MacError error) => switch (error) {
    Refused(:final code, :final text) => PairProblem(PairTrouble.refused, code: code, text: text),
    Unreachable(:final why) => PairProblem(PairTrouble.unreachable, why: why),
    Trouble.faceCancelled => const PairProblem(PairTrouble.faceCancelled),
    Trouble.faceUnavailable => const PairProblem(PairTrouble.faceUnavailable),
    Trouble.pairAgain || Trouble.locked => const PairProblem(PairTrouble.keys),
    Trouble.lost || Trouble.unreadable => const PairProblem(PairTrouble.lost),
  };

  Json _body(KeyPair keys) => {
    'code': link.code,
    'name': _phoneName,
    'model': _model,
    'request_key': {'type': keys.request.type, 'public': keys.request.point},
    'face_key': {'type': keys.face.type, 'public': keys.face.point},
  };
}
