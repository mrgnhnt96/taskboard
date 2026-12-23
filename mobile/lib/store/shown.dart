import 'package:flutter/foundation.dart';

import '../api/mac_error.dart';
import '../connect/turn.dart';
import '../models/mac_event.dart';
import 'mac_store.dart';

/// Something shown of a Mac, which its events keep up to date. The screen that asked for one disposes of it.
abstract class Shown extends ChangeNotifier {
  Shown(this.store) : _reader = Rereader(store.pace.reread);

  @protected
  final MacStore store;
  final Rereader _reader;
  var _isGone = false;
  MacError? _trouble;

  /// It was disposed of, so nobody has to be told any more.
  bool get isGone => _isGone;

  /// Why the last read failed. What was shown before stays.
  MacError? get trouble => _trouble;

  /// It was read once, now or for the saved copy.
  @protected
  bool get hasContent;

  /// It was never read, and asking again by itself won't help.
  bool get isUnreadable => !hasContent && isFinal(_trouble);

  /// Reads it now. Tells whether it's worth going on when it changed meanwhile.
  @protected
  Future<bool> load();

  void take(MacEvent event);

  /// Writes what's shown now to the saved copy.
  void save() {}

  /// What's shown may be behind the Mac.
  @protected
  void want() => _reader.want();

  /// Reads what isn't fresh, when there's a stream.
  void catchUp() {
    if (store.isConnected && !_isGone) _reader.run(load);
  }

  /// For pulling down to refresh, and Try again.
  Future<void> refresh() async {
    want();
    store.tryNow();
    catchUp();
    await _reader.finished();
  }

  @protected
  void failed(MacError? trouble) => _trouble = trouble;

  /// Asking again by itself won't change the Mac's mind.
  @protected
  static bool isFinal(MacError? error) => switch (error) {
    Refused(:final wait) => wait == null,
    _ => error == Trouble.unreadable,
  };

  @protected
  void changed() {
    if (!_isGone) notifyListeners();
  }

  @override
  void dispose() {
    _isGone = true;
    _reader.stop();
    store.drop(this);
    super.dispose();
  }
}

/// Reads one thing again and again, not too often, and never twice at a time.
class Rereader {
  Rereader(this._pace);

  final Duration _pace;
  final _turn = Turn();
  var _isStale = true;
  Future<void>? _running;
  Stopwatch? _last;

  /// Another read is needed, even while one is on: that one may have missed the change.
  void want() => _isStale = true;

  /// Reads until nothing is stale. `read` tells whether it's worth going on.
  void run(Future<bool> Function() read) {
    if (_isStale && _running == null && !_turn.isOver) _running = _run(read);
  }

  Future<void> _run(Future<bool> Function() read) async {
    try {
      while (_isStale) {
        if (_last case final last? when last.elapsed < _pace) await _turn.sleep(_pace - last.elapsed);
        if (_turn.isOver) return;
        _isStale = false;
        _last = Stopwatch()..start();
        if (!await read()) {
          _isStale = true;
          return;
        }
      }
    } finally {
      _running = null;
    }
  }

  /// Ends when the read that's on does.
  Future<void> finished() async => _running;

  void stop() => _turn.end();
}
