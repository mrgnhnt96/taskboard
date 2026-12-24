import 'package:clock/clock.dart';

import '../connect/turn.dart';
import '../connect/wire.dart';
import '../sign/keys.dart';
import '../sign/signer.dart';
import 'call.dart';
import 'mac_error.dart';

/// Signs requests to one Mac, sends them to the address it's given, and reads what comes back.
///
/// It sends a request a second time in two cases only: the Mac said the phone's clock is off, or that it needs
/// Face ID. Both mean the Mac didn't do it.
///
/// Throws a [MacError], or [WireError.notSent] when nothing got to the Mac and another address may.
class MacClient {
  MacClient({required this.mac, required String phone, required KeyPair keys, required this.wire})
    : _signer = Signer(mac: mac, phone: phone, keys: keys);

  final String mac;
  final Wire wire;
  final Signer _signer;

  /// How far the Mac's clock is ahead of this phone's, in milliseconds.
  var _ahead = 0;

  /// The Mac asked to be left alone until then, and what it said.
  ({Stopwatch since, Duration wait, Refused refusal})? _quiet;

  /// `face` is asked for a face when the call needs one. One that already passed isn't asked for again. The answer
  /// isn't waited for once `until` is over.
  Future<Answer> send(Call call, {required Uri to, FacePrompt? face, Turn? until}) =>
      _exchange(call, to, face, until, wire.send, (answer) => answer);

  /// Asks for the owner's face now, for calls that come later.
  Future<void> unlock(FacePrompt face) => _keyed(() => face.pass(_signer.keys));

  Future<OpenAnswer> open(Call call, {required Uri at, FacePrompt? face, Turn? until}) =>
      _exchange(call, at, face, until, wire.open, (open) => open.head);

  Future<Got> _exchange<Got>(
    Call call,
    Uri address,
    FacePrompt? face,
    Turn? until,
    Future<Got> Function(WireRequest) send,
    Answer Function(Got) head,
  ) async {
    if (_quiet case final quiet? when quiet.since.elapsed < quiet.wait) throw quiet.refusal;
    final prompt = face ?? FacePrompt(call.reason);
    var (fixedClock, needsFace) = (false, call.face);
    try {
      while (true) {
        final request = await _signed(call, address, needsFace ? prompt : null, until);
        final Got got;
        try {
          got = await send(request);
        } on WireError catch (error) {
          if (error == WireError.notSent) rethrow;
          throw Trouble.lost;
        }
        final answer = head(got);
        if (answer.header('X-Taskboard-Mac') != mac) {
          if (got is OpenAnswer) got.bytes.listen(null).cancel().ignore();
          throw Trouble.unreadable;
        }
        if (answer.status == 200) return got;

        final refusal = Refused.from(answer);
        switch (refusal.code) {
          case RefusalCode.clock when !fixedClock && refusal.now != null:
            fixedClock = true;
            _ahead = refusal.now! - clock.now().millisecondsSinceEpoch;
          case RefusalCode.needsFaceId when !needsFace:
            needsFace = true;
          case RefusalCode.slowDown:
            _quiet = (since: Stopwatch()..start(), wait: refusal.wait ?? const Duration(minutes: 1), refusal: refusal);
            throw refusal;
          default:
            throw refusal;
        }
      }
    } finally {
      if (face == null) prompt.done();
    }
  }

  Future<WireRequest> _signed(Call call, Uri address, FacePrompt? face, Turn? until) => _keyed(() async {
    final check = await face?.pass(_signer.keys);
    // Taken once the prompt is gone: it can stay up for longer than the Mac lets a request take.
    final stamp = Stamp.now(ahead: _ahead);
    final signed = await _signer.headers(
      method: call.method,
      target: call.target,
      body: call.body,
      sha256: call.sha256,
      stamp: stamp,
      face: check,
    );
    return WireRequest(
      address: address,
      target: call.target,
      method: call.method,
      headers: {...call.headers, ...signed},
      body: call.body,
      timeout: call.timeout,
      until: until,
    );
  });

  static Future<T> _keyed<T>(Future<T> Function() use) async {
    try {
      return await use();
    } on KeyError catch (error) {
      throw switch (error) {
        KeyError.cancelled => Trouble.faceCancelled,
        KeyError.facesChanged => Trouble.pairAgain,
        KeyError.faceUnavailable => Trouble.faceUnavailable,
        KeyError.notMade || KeyError.keychain => Trouble.locked,
      };
    }
  }
}
