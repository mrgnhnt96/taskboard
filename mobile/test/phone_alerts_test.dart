import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/native/alerts.dart';

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();
  const channel = MethodChannel('com.mrgnhnt.taskboard/alerts');
  final messenger = TestDefaultBinaryMessengerBinding.instance.defaultBinaryMessenger;
  tearDown(() => messenger.setMockMethodCallHandler(channel, null));

  // As Swift's `told` writes them.
  final question = <Object?, Object?>{
    'id': 'one',
    'title': 'Question',
    'about': '',
    'text': 'Which page?',
    'mac': 'mac_1',
    'what': 'question',
    'key': 'k_1',
    'in_needs': true,
    'ref': 'T12',
  };
  final plan = <Object?, Object?>{...question, 'id': 'two', 'what': 'plan', 'ref': 'G3', 'plan': 7};

  test('reads what’s shown from Swift', () async {
    messenger.setMockMethodCallHandler(channel, (call) async => call.method == 'delivered' ? [question, plan] : null);
    final shown = await PhoneAlerts().delivered();
    expect(shown.map((alert) => (alert.id, alert.key, alert.isInNeeds, alert.ref, alert.plan)), [
      ('one', 'k_1', true, 'T12', null),
      ('two', 'k_1', true, 'G3', 7),
    ]);
  });

  test('reads the one that was tapped from Swift', () async {
    messenger.setMockMethodCallHandler(channel, (call) async => call.method == 'tapped' ? plan : null);
    expect((await PhoneAlerts().tapped())?.plan, 7);
    messenger.setMockMethodCallHandler(channel, (call) async => null);
    expect(await PhoneAlerts().tapped(), isNull);
  });
}
