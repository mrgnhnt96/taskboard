import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';

import 'app.dart';

void main() {
  testWidgets('lets the streams go in the background only', (tester) async {
    final opened = await tester.open({'one'}), store = opened.macs.all.single;
    await tester.until(() => store.isConnected, 'connecting');
    // Face ID, or the app switcher.
    tester.goTo([AppLifecycleState.inactive]);
    expect(store.isConnected, isTrue);
    tester.goTo([AppLifecycleState.hidden, AppLifecycleState.paused]);
    expect(store.isConnected, isFalse);
    tester.goTo([AppLifecycleState.hidden, AppLifecycleState.inactive, AppLifecycleState.resumed]);
    await tester.until(() => store.isConnected, 'connecting again');
    await tester.close();
  });

  testWidgets('connects from a link that’s opened', (tester) async {
    final opened = await tester.open({'new'});
    await tester.shows('Studio is connected');
    expect(opened.macs.all.single.name, 'Studio');

    // One that iOS hands to the app that's open already.
    final message = const JSONMethodCodec().encodeMethodCall(
      const MethodCall('pushRouteInformation', {'location': 'taskboard-pair://v2?mac=mac_1'}),
    );
    await tester.binding.defaultBinaryMessenger.handlePlatformMessage('flutter/navigation', message, (_) {});
    await tester.shows('That code is from a newer Taskboard. Update this app, then scan it again.');
    await tester.close();
  });
}
