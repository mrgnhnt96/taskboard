import 'dart:async';

/// Something that goes on for a while and can be stopped, with everything it started.
class Turn {
  var _isOver = false;
  final _ends = <void Function()>{};

  bool get isOver => _isOver;

  void end() {
    if (_isOver) return;
    _isOver = true;
    for (final end in [..._ends]) {
      end();
    }
    _ends.clear();
  }

  /// Told when it's stopped, or at once if it was.
  void onEnd(void Function() end) => _isOver ? end() : _ends.add(end);

  /// The same stream, which ends early when this does.
  Stream<T> during<T>(Stream<T> all) {
    final some = StreamController<T>();
    some.onListen = () {
      final from = all.listen(some.add, onError: some.addError, onDone: some.close);
      some
        ..onPause = from.pause
        ..onResume = from.resume
        ..onCancel = from.cancel;
      onEnd(() {
        from.cancel().ignore();
        some.close().ignore();
      });
    };
    return some.stream;
  }

  /// Waits, but no longer than the turn lasts.
  Future<void> sleep(Duration time) {
    if (_isOver) return Future.value();
    final over = Completer<void>();
    late final Timer timer;
    void finish() {
      timer.cancel();
      _ends.remove(finish);
      over.complete();
    }

    timer = Timer(time, finish);
    _ends.add(finish);
    return over.future;
  }
}
