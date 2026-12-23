import 'package:flutter/services.dart';

import '../alerts/alert.dart';

/// iOS's notifications, by way of `ios/Runner/AlertsChannel.swift`. What's done while Flutter isn't running is in
/// `ios/Runner/Alerts.swift`.
class PhoneAlerts implements AlertCentre {
  PhoneAlerts() {
    _channel.setMethodCallHandler((call) async {
      switch (call.method) {
        case 'tapped':
          _onTapped();
        case 'token':
          _onToken(call.arguments as String);
      }
    });
  }

  static const _channel = MethodChannel('com.mrgnhnt.taskboard/alerts');

  void Function() _onTapped = () {};
  void Function(String) _onToken = (_) {};

  @override
  set onTapped(void Function() onTapped) => _onTapped = onTapped;
  @override
  set onToken(void Function(String token) onToken) => _onToken = onToken;

  @override
  Future<AlertPermission> permission() => _permission('permission');
  @override
  Future<AlertPermission> ask() => _permission('ask');

  Future<AlertPermission> _permission(String how) async =>
      AlertPermission.values.byName((await _channel.invokeMethod<String>(how))!);

  @override
  void register() => _channel.invokeMethod<void>('register').ignore();

  @override
  Future<List<Alert>> delivered() async => [
    for (final told in await _channel.invokeListMethod<Map<Object?, Object?>>('delivered') ?? const [])
      Alert.from(told.cast<String, Object?>()),
  ];

  @override
  void remove(List<String> ids) => _channel.invokeMethod<void>('remove', ids).ignore();
  @override
  void count(Map<String, int> needs) => _channel.invokeMethod<void>('count', needs).ignore();

  @override
  Future<Alert?> tapped() async => switch (await _channel.invokeMapMethod<String, Object?>('tapped')) {
    final told? => Alert.from(told),
    null => null,
  };
}
