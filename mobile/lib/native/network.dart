import 'dart:async';

import 'package:flutter/services.dart';

import '../connect/address.dart';
import '../connect/surroundings.dart';

/// The network around this phone: `ios/Taskboard/Connect/Surroundings.swift`, by way of
/// `ios/Runner/NetworkChannel.swift`.
class PhoneSurroundings implements Surroundings {
  PhoneSurroundings() {
    _channel.setMethodCallHandler((call) async {
      switch (call.method) {
        case 'changed':
          _isLocal = call.arguments as bool;
          _changes.add(_isLocal!);
        case 'found':
          final said = call.arguments as Map<Object?, Object?>;
          final address = localAddress(said['address']! as String);
          if (address != null) _looks[said['look']]?.add(Found(address));
        case 'denied':
          _looks[(call.arguments as Map<Object?, Object?>)['look']]?.add(const Denied());
      }
    });
    _channel.invokeMethod<void>('watch').ignore();
  }

  static const _channel = MethodChannel('com.mrgnhnt.taskboard/network');

  final _changes = StreamController<bool>.broadcast();
  final _looks = <int, StreamController<Look>>{};
  bool? _isLocal;
  var _count = 0;

  @override
  Stream<bool> changes() => Stream.multi((more) {
    if (_isLocal case final isLocal?) more.add(isLocal);
    final heard = _changes.stream.listen(more.add);
    more.onCancel = heard.cancel;
  });

  @override
  Stream<Look> look({required String mac, required String cert}) {
    final look = ++_count;
    final seen = _looks[look] = StreamController<Look>();
    seen
      ..onListen = () {
        _channel.invokeMethod<void>('look', {'look': look, 'mac': mac, 'cert': cert}).ignore();
      }
      ..onCancel = () {
        _looks.remove(look);
        _channel.invokeMethod<void>('stop', {'look': look}).ignore();
      };
    return seen.stream;
  }

  @override
  Future<bool> isNear(Uri address) async =>
      await _channel.invokeMethod<bool>('near', {'address': '$address'}) ?? true;
}
