import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/call.dart';
import '../api/mac_client.dart';
import '../api/mac_error.dart';
import '../api/read.dart';
import '../models/mac.dart';
import '../models/mac_event.dart';
import '../sign/keys.dart';
import 'address.dart';
import 'addresses.dart';
import 'event_lines.dart';
import 'pace.dart';
import 'reach.dart';
import 'surroundings.dart';
import 'turn.dart';
import 'wire.dart';

@immutable
sealed class LinkState {
  const LinkState([this._what]);

  final Object? _what;

  @override
  bool operator ==(Object other) =>
      other is LinkState && other.runtimeType == runtimeType && other._what == _what;

  @override
  int get hashCode => Object.hash(runtimeType, _what);
}

/// The app is in the background, or just opened.
class Off extends LinkState {
  const Off();
}

/// Finding the Mac, or finding it again.
class Looking extends LinkState {
  const Looking();
}

class Connected extends LinkState {
  const Connected(this.way) : super(way);
  final Way way;
}

class CantReach extends LinkState {
  const CantReach(this.why) : super(why);
  final WhyNot why;
}

/// This app is too old for the Mac.
class OldApp extends LinkState {
  const OldApp(this.text) : super(text);
  final String text;
}

/// The Mac is too old for this app.
class OldMac extends LinkState {
  const OldMac(this.text) : super(text);
  final String text;
}

/// The Mac no longer knows this phone.
class Unpaired extends LinkState {
  const Unpaired();
}

/// The connection to one Mac while the app is in the foreground: finds it, holds its event stream, and moves both to a
/// better address when the network changes.
class MacLink extends ChangeNotifier {
  MacLink({
    required this._client,
    required this._cert,
    required this._addresses,
    required this._surroundings,
    this._pace = const Pace(),
  });

  final MacClient _client;
  final String? _cert;
  final Surroundings _surroundings;
  final Pace _pace;
  Addresses _addresses;

  void Function(MacEvent) onEvent = (_) {};
  void Function(Addresses) onAddresses = (_) {};

  /// There was a connection until now.
  void Function() onLost = () {};

  /// Nobody holds on to it any more, though something asked before may still be on its way.
  var _isGone = false;
  LinkState _state = const Off();
  WhyNot? _lastReason;
  String? _lastEvent;

  var _onLocalNetwork = true;

  /// The address the stream is on.
  WayIn? _wayIn;
  StreamSubscription<bool>? _network;

  /// Works towards a stream until there is one.
  Turn? _connecting;

  /// The search `_connecting` is on, for an action that needs an address meanwhile.
  ({Turn turn, Future<Reached> reached})? _finding;
  Turn? _stream;

  /// While on Tailscale: waits for the local network to have the Mac again.
  Turn? _homecoming;

  /// The stream is on its way to a better address.
  var _moving = false;
  var _failures = 0;

  /// Nothing says what was missed when the last stream ended before its first numbered event.
  var _missed = false;

  /// There was a stream before this one.
  var _met = false;

  LinkState get state => _state;

  /// Why the last search failed. It stays while the next one is on, so what's said of the Mac doesn't come and go.
  WhyNot? get lastReason => _lastReason;

  /// The last event that came, to carry on from.
  String? get lastEvent => _lastEvent;
  Addresses get addresses => _addresses;
  bool get isConnected => _state is Connected;

  void _become(LinkState state) {
    if (state == _state || _isGone) return;
    final wasConnected = isConnected;
    _state = state;
    if (state is! Looking) _lastReason = state is CantReach ? state.why : null;
    if (wasConnected && !isConnected) onLost();
    notifyListeners();
  }

  // Foreground and background

  void start() {
    if (_network != null) return;
    var first = true;
    _network = _surroundings.changes().listen((local) {
      // What the first one tells is the network the app opened on, where the search already started.
      final changed = !first || local != _onLocalNetwork;
      first = false;
      _onLocalNetwork = local;
      if (changed) _networkChanged();
    });
    _networkChanged();
  }

  void stop() {
    _end();
    _become(const Off());
  }

  void _end() {
    _network?.cancel().ignore();
    _connecting?.end();
    _finding?.turn.end();
    _stream?.end();
    _homecoming?.end();
    _network = null;
    _connecting = null;
    _finding = null;
    _stream = null;
    _homecoming = null;
    _wayIn = null;
    _moving = false;
  }

  @override
  void dispose() {
    _end();
    _isGone = true;
    onEvent = (_) {};
    onAddresses = (_) {};
    onLost = () {};
    _client.wire.refresh();
    super.dispose();
  }

  /// Tries at once instead of waiting for the next try.
  void tryNow() {
    if (_network != null && _stream == null) _networkChanged();
  }

  void _networkChanged() {
    _failures = 0;
    // The old address may never answer from here, so nothing new goes to it.
    _wayIn = null;
    _client.wire.refresh();
    _connect();
  }

  // The stream

  /// Starts over from the first way in. A stream that's still open stays until the new one is.
  void _connect({Duration? wait}) {
    _connecting?.end();
    _finding?.turn.end();
    _finding = null;
    _homecoming?.end();
    _moving = false;
    if (_stream == null && wait == null) _become(const Looking());
    unawaited(_keepTrying(_connecting = Turn(), wait));
  }

  Future<void> _keepTrying(Turn turn, Duration? wait) async {
    var next = wait;
    do {
      if (next != null) await turn.sleep(next);
      if (turn.isOver) return;
      next = await _attempt(turn);
      if (turn.isOver) return;
    } while (next != null);
    _connecting = null;
  }

  /// Null once the stream is open; else how long to wait before the next try.
  Future<Duration?> _attempt(Turn turn) async {
    final (:wayIn, :why) = await _search();
    if (turn.isOver) return null;
    if (wayIn == null) {
      if (_stream == null && why != null) _become(CantReach(why));
      return _retry();
    }
    final (:opened, :wait) = await _open(wayIn, turn);
    if (opened) return null;
    if (_wayIn == wayIn) _wayIn = null;
    return wait ?? _retry();
  }

  Duration _retry() {
    final wait = _pace.retries[_failures < _pace.retries.length ? _failures : _pace.retries.length - 1];
    _failures += 1;
    return wait;
  }

  static const _failed = (opened: false, wait: null);

  /// Opens the stream at an address, where the last one left off, and drops the last one. When it fails, `wait` is how
  /// long the Mac asked to be left alone.
  Future<({bool opened, Duration? wait})> _open(WayIn wayIn, Turn turn) async {
    final from = _lastEvent;
    final call = Call(
      target: Call.path(['phone', 'events']),
      headers: {'Accept': 'text/event-stream', 'Last-Event-ID': ?from},
      timeout: _pace.silence,
    );
    try {
      final answer = await _client.open(call, at: wayIn.url, until: turn);
      if (turn.isOver) {
        answer.bytes.listen(null).cancel().ignore();
        return _failed;
      }
      final old = _stream;
      _missed = _met && from == null;
      _met = true;
      _stream = _follow(answer);
      old?.end();
      _wayIn = wayIn;
      _moving = false;
      _become(Connected(wayIn.way));
      _watchForHome();
      return (opened: true, wait: null);
    } on Refused catch (refusal) {
      if (turn.isOver) return _failed;
      _settle(refusal);
      return (opened: false, wait: refusal.wait);
    } on MacError {
      return _failed;
    } on WireError {
      return _failed;
    }
  }

  Turn _follow(OpenAnswer answer) {
    final turn = Turn();
    final lines = EventLines();
    void ended() {
      if (turn.isOver) return;
      turn.end();
      _streamEnded();
    }

    final following = answer.bytes.listen(
      (piece) {
        for (final raw in lines.read(piece)) {
          if (turn.isOver) return;
          _take(raw);
        }
      },
      onError: (_) => ended(),
      onDone: ended,
      cancelOnError: true,
    );
    turn.onEnd(() => following.cancel().ignore());
    return turn;
  }

  void _take(RawEvent raw) {
    if (raw.id case final id?) _lastEvent = id;
    final MacEvent? event;
    try {
      event = MacEvent.from(raw);
    } on Object {
      // Skipped like one this app doesn't know, so it can't stop the ones after it.
      return;
    }
    switch (event) {
      case null:
        return;
      case Hello(:final mac):
        _failures = 0;
        _learn(mac);
      case MacChanged(:final mac):
        _learn(mac);
      case Removed():
        _end();
        _become(const Unpaired());
      default:
    }
    onEvent(event);
    if (event is Hello && _missed) {
      _missed = false;
      onEvent(const Reset());
    }
  }

  void _streamEnded() {
    _stream = null;
    _wayIn = null;
    _become(const Looking());
    // While moving, `_homecoming` is what opens the new one.
    if (!_moving) _homecoming?.end();
    // The Mac closes the old stream when this phone opens a new one.
    if (_connecting == null && !_moving) _connect(wait: _retry());
  }

  /// Saves where the Mac says it is. A Mac with no local address now keeps the last one: it may be back there.
  void _learn(Mac mac) {
    final (local, away) = (mac.localUrl, mac.awayUrl);
    _remember(
      Addresses(
        local: (local == null ? null : localAddress(local)) ?? _addresses.local,
        away: away == null ? null : awayAddress(away),
      ),
    );
  }

  void _remember(Addresses addresses) {
    if (addresses == _addresses) return;
    _addresses = addresses;
    onAddresses(addresses);
  }

  /// Stops for the refusals that trying again can't change.
  void _settle(Refused refusal) {
    switch (refusal.code) {
      case RefusalCode.unpaired when _state is! Unpaired:
        _end();
        _become(const Unpaired());
        // Told the same way as when the Mac removes this phone while it's connected.
        onEvent(const Removed());
      case RefusalCode.oldApp:
        _end();
        _become(OldApp(refusal.text));
      case RefusalCode.oldMac:
        _end();
        _become(OldMac(refusal.text));
      default:
    }
  }

  // Finding the Mac

  Future<Reached> _search() {
    if (_finding case final finding?) return finding.reached;
    final turn = Turn();
    final reach = Reach(
      mac: _client.mac,
      cert: _cert,
      local: _addresses.local,
      away: _addresses.away,
      onLocalNetwork: _onLocalNetwork,
      surroundings: _surroundings,
      pace: _pace,
      answers: _answers,
    );
    final reached = reach.find(turn).then((reached) {
      if (turn.isOver) return (wayIn: null, why: null);
      _finding = null;
      if (reached.wayIn case final wayIn?) {
        _wayIn = wayIn;
        _keep(wayIn);
      }
      return reached;
    });
    _finding = (turn: turn, reached: reached);
    return reached;
  }

  /// Saves an address found over Bonjour, now that the Mac answered there.
  void _keep(WayIn wayIn) {
    if (wayIn.way == Way.bonjour) _remember(Addresses(local: wayIn.url, away: _addresses.away));
  }

  /// Any answer signed for by the right Mac will do, a refusal too: the stream finds out what's wrong.
  Future<bool> _answers(Uri address, Turn turn) async {
    try {
      await _client.send(Call(target: Read.mac.target, timeout: _pace.answer), to: address, until: turn);
      return true;
    } on Refused {
      return true;
    } on MacError {
      return false;
    } on WireError {
      return false;
    }
  }

  void _watchForHome() {
    _homecoming?.end();
    _homecoming = null;
    final cert = _cert;
    if (_wayIn?.way != Way.away || cert == null) return;
    final turn = _homecoming = Turn();
    late final StreamSubscription<Look> looking;
    looking = _surroundings.look(mac: _client.mac, cert: cert).listen((look) async {
      if (look is! Found) return;
      looking.pause();
      if (await _answers(look.address, turn) && !turn.isOver) await _goHome(look.address, turn);
      looking.resume();
    });
    turn.onEnd(() => looking.cancel().ignore());
  }

  Future<void> _goHome(Uri address, Turn turn) async {
    final home = (way: Way.bonjour, url: address);
    _keep(home);
    _moving = true;
    final (:opened, wait: _) = await _open(home, turn);
    if (turn.isOver) return;
    _moving = false;
    if (!opened && _stream == null) _connect(wait: _retry());
  }

  // Asking

  /// Sends to the address the stream is on. When that doesn't connect, nothing was sent, so the Mac is looked for once
  /// more. Nothing is kept to send later. Throws a [MacError].
  Future<Answer> send(Call call, {FacePrompt? face, Turn? until}) async {
    // One prompt for both tries.
    final prompt = face ?? FacePrompt(call.reason);
    var tries = 0;
    try {
      while (true) {
        final address = await _address();
        if (until?.isOver ?? false) throw Trouble.lost;
        tries += 1;
        try {
          return await _client.send(call, to: address, face: prompt, until: until);
        } on WireError {
          if (until?.isOver ?? false) throw Trouble.lost;
          if (tries > 1) throw Unreachable(await _reason());
          if (_wayIn?.url == address) _wayIn = null;
        } on Refused catch (refusal) {
          _settle(refusal);
          rethrow;
        }
      }
    } finally {
      if (face == null) prompt.done();
    }
  }

  Future<WhyNot> _reason() async {
    final local = _addresses.local;
    return Reach.reason(
      onLocalNetwork: _onLocalNetwork,
      isNear: local == null || await _surroundings.isNear(local),
      hasAway: _addresses.away != null,
      permission: true,
    );
  }

  Future<Uri> _address() async {
    while (true) {
      if (_isGone) throw Trouble.pairAgain;
      if (_wayIn case final wayIn?) return wayIn.url;
      // Without the stream, nothing says which network the phone is on.
      if (_network == null) _onLocalNetwork = await _surroundings.changes().first;
      final (:wayIn, :why) = await _search();
      if (wayIn != null) return wayIn.url;
      if (why != null) throw Unreachable(why);
      // The network changed meanwhile, and another search is on.
    }
  }

  Future<T> read<T>(Read<T> read) async => read.value((await send(read.call)).body);

  Future<T> perform<T>(Act<T> act, {FacePrompt? face, Turn? until}) async =>
      act.value((await send(act.call, face: face, until: until)).body);

  /// Asks for the owner's face now, for what's sent with it later.
  Future<void> unlock(FacePrompt face) => _client.unlock(face);
}
