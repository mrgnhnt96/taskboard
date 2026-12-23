import 'dart:async';

import '../connect/surroundings.dart';

/// A network to move about in.
class StandInSurroundings implements Surroundings {
  /// `look` is what Bonjour finds of each Mac.
  StandInSurroundings({this._onLocalNetwork = true, Map<String, Look> look = const {}}) : _look = {...look};

  bool _onLocalNetwork;
  var _isNear = true;
  final Map<String, Look> _look;
  final _listeners = <StreamController<bool>>{};
  final _lookers = <StreamController<Look>, String>{};

  /// Moves to another network, which the app is told of.
  void move({required bool onLocalNetwork, bool isNear = true}) {
    _onLocalNetwork = onLocalNetwork;
    _isNear = isNear;
    for (final listener in _listeners) {
      listener.add(onLocalNetwork);
    }
  }

  void show(Look? look, {required String of}) {
    if (look == null) {
      _look.remove(of);
      return;
    }
    _look[of] = look;
    _lookers.forEach((looker, mac) {
      if (mac == of) looker.add(look);
    });
  }

  @override
  Future<bool> isNear(Uri address) async => _isNear;

  @override
  Stream<bool> changes() {
    final listener = StreamController<bool>();
    listener
      ..onListen = () {
        _listeners.add(listener);
        listener.add(_onLocalNetwork);
      }
      ..onCancel = () => _listeners.remove(listener);
    return listener.stream;
  }

  @override
  Stream<Look> look({required String mac, required String cert}) {
    final looker = StreamController<Look>();
    looker
      ..onListen = () {
        _lookers[looker] = mac;
        if (_look[mac] case final look?) looker.add(look);
      }
      ..onCancel = () => _lookers.remove(looker);
    return looker.stream;
  }
}
