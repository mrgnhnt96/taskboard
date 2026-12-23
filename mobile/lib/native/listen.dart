import 'dart:async';

import 'package:flutter/services.dart';

import '../compose/listener.dart';

/// The iPhone's own speech recognition. Its Swift is `ListenChannel`.
class PhoneListener implements Listener {
  PhoneListener() {
    _channel.setMethodCallHandler(_took);
  }

  static const _channel = MethodChannel('com.mrgnhnt.taskboard/listen');

  void Function(Heard)? _hear;

  /// The recognition that was asked for, and the one that Swift is on. What comes in between is of the one before.
  var _asked = 0, _on = 0;

  @override
  Future<ListenTrouble?> start(void Function(Heard) hear) async {
    final round = ++_asked;
    _hear = hear;
    String? trouble;
    try {
      trouble = await _channel.invokeMethod<String>('start', round);
    } on PlatformException {
      trouble = 'unavailable';
    } on MissingPluginException {
      trouble = 'unavailable';
    }
    if (trouble == null) return null;
    if (_asked == round) _hear = null;
    return trouble == 'denied' ? ListenTrouble.denied : ListenTrouble.unavailable;
  }

  @override
  void again() {
    if (_hear != null) unawaited(_channel.invokeMethod<void>('again', ++_asked));
  }

  @override
  void stop() {
    _asked++;
    _hear = null;
    unawaited(_channel.invokeMethod<void>('stop'));
  }

  Future<void> _took(MethodCall call) async {
    if (call.method == 'again') {
      _on = call.arguments as int;
      return;
    }
    final hear = _hear;
    if (hear == null || _on != _asked) return;
    switch (call.method) {
      case 'words':
        hear(HeardWords(call.arguments as String));
      case 'level':
        hear(HeardLevel(call.arguments as double));
      case 'kept':
        hear(const HeardAll());
      case 'ended':
        _hear = null;
        hear(const HeardEnd());
    }
  }
}
