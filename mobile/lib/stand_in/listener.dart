import 'dart:async';
import 'dart:math';

import '../compose/listener.dart';

/// Hears the same sentence each time, a word at a time, or whatever a test says.
class StandInListener implements Listener {
  StandInListener({this.trouble, this.says = 'Goals finish on time even when a wave runs long'});

  ListenTrouble? trouble;

  /// Null leaves the talking to a test.
  final String? says;
  void Function(Heard)? _hear;
  Timer? _talking;
  var _said = 0;

  bool get isListening => _hear != null;

  void say(Heard heard) => _hear?.call(heard);

  @override
  Future<ListenTrouble?> start(void Function(Heard) hear) async {
    if (trouble != null) return trouble;
    _hear = hear;
    _talk();
    return null;
  }

  void _talk() {
    final words = says?.split(' ');
    if (words == null) return;
    _said = 0;
    var ticks = 0;
    _talking = Timer.periodic(const Duration(milliseconds: 80), (_) {
      ticks++;
      say(HeardLevel(_said < words.length ? (0.35 + 0.3 * sin(ticks * 0.9) + 0.2 * sin(ticks * 2.3)).clamp(0, 1) : 0.04));
      if (ticks % 4 == 0 && _said < words.length) say(HeardWords(words.take(++_said).join(' ')));
    });
  }

  /// What was said stays said: it has no more to say.
  @override
  void again() => _said = says?.split(' ').length ?? 0;

  @override
  void stop() {
    _hear = null;
    _talking?.cancel();
  }
}
