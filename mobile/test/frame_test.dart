import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/frame/dock.dart';

import 'app.dart';

void main() {
  const studio = 'mac_5dQ0hZ7rTqWc';

  testWidgets('has three tabs, and Releases is reached from Goals', (tester) async {
    await tester.open({});
    await tester.until(() => tester.id('list-needs').evaluate().isNotEmpty);
    for (final tab in ['needs', 'goals', 'ideas']) {
      expect(tester.id('tab-$tab'), findsOne);
    }
    expect(tester.id('tab-releases'), findsNothing);
    await tester.tapOn('tab-goals');
    await tester.tapOn('releases');
    expect(tester.id('page-releases'), findsOne);
    expect(tester.id('tab-goals').hitTestable(), findsOne);
    await tester.tapOn('back');
    expect(tester.id('page-goals'), findsOne);
    await tester.close();
  });

  testWidgets('Search opens over the page it’s on, and Back returns there', (tester) async {
    await tester.open({});
    await tester.tapOn('tab-goals');
    await tester.until(() => tester.id('goal-G3').evaluate().isNotEmpty, 'the goals');
    await tester.tapOn('goal-G3');
    expect(tester.id('page-goal'), findsOne);
    await tester.tapOn('search');
    expect(tester.id('page-search'), findsOne);
    expect(tester.id('search').hitTestable(), findsNothing);
    await tester.tapOn('back');
    expect(tester.id('page-search'), findsNothing);
    expect(tester.id('page-goal'), findsOne);
    await tester.close();
  });

  testWidgets('one Mac at a time, in every tab', (tester) async {
    await tester.open({});
    await tester.tapOn('tab-goals');
    await tester.until(() => tester.id('goal-G3').evaluate().length == 2, 'the goals of both');
    await tester.tapOn('macs');
    await tester.tapWithin('mac-$studio', 'macs.list.mac.row');
    expect(tester.id('goal-G3'), findsOne);
    await tester.close();
  });

  testWidgets('a list that ends before the screen does reads on by itself', (tester) async {
    await tester.open({'one'});
    await tester.tapOn('tab-goals');
    await tester.until(() => tester.id('goal-G5').evaluate().isNotEmpty, 'the second page');
    await tester.close();
  });

  testWidgets('a page is scrolled by its name, still once its bar is pinned', (tester) async {
    await tester.open({'one'});
    await tester.until(() => find.textContaining('Main is broken').evaluate().isNotEmpty);
    await tester.rest();
    SemanticsNode list() => find.semantics.byPredicate((node) => node.identifier == 'list-needs').evaluate().single;
    final position = tester
        .state<ScrollableState>(find.descendant(of: tester.id('list-needs'), matching: find.byType(Scrollable)).first)
        .position;
    expect(list().getSemanticsData().hasAction(SemanticsAction.scrollDown), isFalse);
    for (final (action, isUp) in [
      (SemanticsAction.scrollUp, false),
      (SemanticsAction.scrollUp, false),
      (SemanticsAction.scrollDown, true),
    ]) {
      final before = position.pixels;
      list().owner!.performAction(list().id, action);
      await tester.rest();
      expect(position.pixels, isUp ? lessThan(before) : greaterThan(before));
    }
    await tester.close();
  });

  testWidgets('the menu of what can be new takes the page’s place', (tester) async {
    await tester.open({});
    await tester.tapOn('new');
    expect(tester.id('new-prompt'), findsOne);
    expect(tester.id('tab-goals').hitTestable(), findsNothing);
    await tester.tapOn('new-prompt');
    expect(tester.id('page-new-prompt'), findsOne);
    expect(tester.id('search').hitTestable(), findsNothing);
    await tester.tapOn('cancel');
    expect(tester.id('tab-goals').hitTestable(), findsOne);
    await tester.close();
  });

  for (final (name, size, text) in [
    ('upright', const Size(393, 852), 1.0),
    ('with large text', const Size(393, 852), 2.0),
    ('on its side', const Size(852, 393), 1.0),
  ]) {
    testWidgets('New closes its menu from the same place, $name', (tester) async {
      await tester.open({}, size: size, text: text);
      await tester.until(() => tester.id('new').evaluate().isNotEmpty);
      final before = tester.getRect(find.byType(NewButton).first);
      await tester.tapOn('new');
      expect(tester.getRect(find.byType(NewButton).last), before);
      await tester.close();
    });
  }

  testWidgets('says why a Mac can’t be reached', (tester) async {
    await tester.open({'one', 'denied'});
    await tester.until(() => find.textContaining('Local Network is off for Taskboard').evaluate().isNotEmpty);
    expect(tester.id('lost-settings'), findsOne);
    await tester.close();
  });

  for (final (name, size) in const [
    ('upright', Size(393, 852)),
    ('narrow', Size(320, 568)),
    ('sideways', Size(852, 393)),
  ]) {
    for (final text in const [1.0, 2.0, 3.1]) {
      testWidgets('everything fits $name with ${text}x text', (tester) async {
        await tester.open({'down'}, size: size, text: text, isStill: true);
        for (final tab in ['goals', 'ideas', 'needs']) {
          await tester.tapOn('tab-$tab');
        }
        await tester.tapOn('search');
        await tester.tapOn('back');
        await tester.tapOn('new');
        await tester.tapOn('new-prompt');
        await tester.tapOn('cancel');
        await tester.tapOn('macs');
        expect(tester.takeException(), isNull);
        await tester.close();
      });
      testWidgets('connecting fits $name with ${text}x text', (tester) async {
        await tester.open({'new'}, size: size, text: text, isStill: true);
        // In large letters its title starts under the actions.
        await tester.until(() => find.text('Studio is connected').evaluate().isNotEmpty, 'connecting');
        await tester.scrollUntilVisible(tester.id('alerts-on'), 100, scrollable: find.byType(Scrollable).first);
        expect(tester.takeException(), isNull);
        await tester.close();
      });
    }
  }
}
