import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/stand_in/launch.dart';
import 'package:taskboard_phone/start/app.dart';
import 'package:taskboard_phone/start/opened.dart';

import 'support.dart';

void main() {
  void goTo(WidgetTester tester, List<AppLifecycleState> states) =>
      states.forEach(tester.binding.handleAppLifecycleStateChanged);

  Future<Opened> open(WidgetTester tester, Set<String> words) async {
    final opened = await standIn(words, fixtures);
    goTo(tester, [AppLifecycleState.resumed]);
    await tester.pumpWidget(PhoneApp(open: () async => opened));
    addTearDown(opened.macs.background);
    return opened;
  }

  /// Lets time pass until it's on the screen, and closes the streams so no timer is left.
  Future<void> shows(WidgetTester tester, String text, {int count = 1}) async {
    for (var i = 0; i < 100 && find.text(text).evaluate().length != count; i++) {
      await tester.pump(const Duration(milliseconds: 100));
      // A stream that's cancelled says so in the real event loop.
      await tester.runAsync(() => Future<void>.delayed(Duration.zero));
    }
    expect(find.text(text), findsNWidgets(count));
  }

  Future<void> close(WidgetTester tester) async {
    await tester.pumpWidget(const SizedBox());
    await tester.pump(const Duration(minutes: 2));
  }

  testWidgets('shows each Mac and what runs on it', (tester) async {
    await open(tester, {});
    await shows(tester, 'Connected', count: 2);
    await shows(tester, 'Gift cards, 2 of 6', count: 2);
    expect(find.bySemanticsIdentifier('mac-mac_5dQ0hZ7rTqWc'), findsOne);
    await close(tester);
  });

  testWidgets('says why a Mac can’t be reached', (tester) async {
    await open(tester, {'one', 'denied'});
    await shows(tester, 'Allow Local Network for this app in Settings');
    await close(tester);
  });

  testWidgets('lets the streams go in the background only', (tester) async {
    final opened = await open(tester, {'one'}), store = opened.macs.all.single;
    await shows(tester, 'Connected');
    // Face ID, or the app switcher.
    goTo(tester, [AppLifecycleState.inactive]);
    expect(store.isConnected, isTrue);
    goTo(tester, [AppLifecycleState.hidden, AppLifecycleState.paused]);
    expect(store.isConnected, isFalse);
    goTo(tester, [AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]);
    await shows(tester, 'Connected');
    await close(tester);
  });

  testWidgets('connects from a link that’s opened', (tester) async {
    final opened = await open(tester, {'new'});
    await shows(tester, 'Connected');
    expect(opened.macs.all.single.name, 'Studio');

    // One that iOS hands to the app that's open already.
    final message = const JSONMethodCodec().encodeMethodCall(
      const MethodCall('pushRouteInformation', {'location': 'taskboard-pair://v2?mac=mac_1'}),
    );
    await tester.binding.defaultBinaryMessenger.handlePlatformMessage('flutter/navigation', message, (_) {});
    await shows(tester, 'That link needs a newer version of this app.');
    await close(tester);
  });
}
