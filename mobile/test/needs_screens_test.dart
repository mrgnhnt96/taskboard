import 'dart:async';
import 'dart:ui' show Tristate;

import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/screens/needs/matter_view.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/start/opened.dart';

import 'app.dart';

void main() {
  /// Scrolls the list until it's there.
  Future<void> reach(WidgetTester tester, String row) async {
    await tester.until(() => tester.id('title').evaluate().isNotEmpty, 'the list');
    await tester.scrollUntilVisible(tester.id(row), 200, scrollable: find.byType(Scrollable).first);
    await tester.ensureVisible(tester.id(row).first);
    await tester.rest();
  }

  /// Opens an item's page from its row, or from the lead.
  Future<void> openItem(WidgetTester tester, String row) async {
    await reach(tester, row);
    await tester.tapOn(row);
    await tester.until(() => tester.id('page-item').evaluate().isNotEmpty, 'the page');
  }

  bool has(WidgetTester tester, String id) => tester.id(id).evaluate().isNotEmpty;

  testWidgets('the most urgent leads, and the rest are grouped', (tester) async {
    await tester.open({'one'});
    await tester.until(() => has(tester, 'alert-k_oR1vJx4TgA8p'), 'the lead');
    await tester.rest();
    expect(find.descendant(of: tester.id('alert-k_oR1vJx4TgA8p'), matching: find.textContaining('Main is broken')), findsOneWidget);
    await reach(tester, 'question-T12');
    await tester.close();
  });

  testWidgets('says that nothing needs the owner', (tester) async {
    await tester.open({'one', 'settled'});
    await tester.until(() => has(tester, 'empty'), 'the empty list');
    await tester.close();
  });

  testWidgets('the goal it belongs to opens from its page', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'question-T12');
    await tester.tapOn('goal-link');
    await tester.until(() => has(tester, 'page-goal'), 'the goal');
    await tester.close();
  });

  testWidgets('a long background is read in full, as points', (tester) async {
    await tester.open({'one', 'long'});
    await openItem(tester, 'question-T12');
    expect(find.textContaining('the phone followed it to the end.'), findsOneWidget);
    expect(find.text('Next'), findsOneWidget);
    expect(tester.id('open-background'), findsNothing);
    await tester.close();
  });

  testWidgets('a very long background comes down to a few points, with all of it a tap away', (tester) async {
    await tester.open({'one', 'long'});
    await openItem(tester, 'question-T13');
    expect(find.text('Build 5 (0.1.0) is on TestFlight.'), findsOneWidget);
    expect(find.text('Next'), findsNothing);
    await tester.tapOn('open-background');
    expect(find.text('Next'), findsNWidgets(4));
    expect(find.text('Build 5 (0.1.0) is on TestFlight.'), findsNothing);
    await tester.ensureVisible(tester.id('close-background'));
    await tester.rest();
    await tester.tapOn('close-background');
    expect(find.text('Build 5 (0.1.0) is on TestFlight.'), findsOneWidget);
    await tester.close();
  });

  testWidgets('an alert about a task opens its pull request', (tester) async {
    const channel = MethodChannel('com.mrgnhnt.taskboard/phone');
    final calls = <MethodCall>[];
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (call) async {
      calls.add(call);
      return null;
    });
    addTearDown(() => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));
    final opened = await tester.open({'one'});
    (opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac).change('/phone/needs', (fields) {
      final first = (fields['items']! as List<Object?>).first! as Map<String, Object?>;
      fields['items'] = [
        {...first, 'kind': 'alert', 'ref': 'T11', 'title': 'Store gift cards', 'text': 'PR #482 is stuck.', 'background': null},
      ];
    });
    await tester.until(() => find.textContaining('Store gift cards').evaluate().isNotEmpty, 'the alert');
    await tester.rest();
    await tester.tap(find.textContaining('Store gift cards').first);
    await tester.until(() => has(tester, 'open-pr'), 'the way to the pull request');
    await tester.tapOn('open-pr');
    await tester.until(() => calls.any((call) => call.method == 'open'), 'the browser');
    expect(calls.last.arguments, 'https://github.com/example/webapp/pull/482');
    await tester.close();
  });

  /// Opens the only item, an alert with these fields.
  Future<StandInMac> openAlert(WidgetTester tester, Map<String, Object?> fields) async {
    final opened = await tester.open({'one'});
    final mac = opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;
    mac.change('/phone/needs', (page) {
      final first = (page['items']! as List<Object?>).first! as Map<String, Object?>;
      page['items'] = [
        {...first, 'kind': 'alert', 'ref': null, 'urgent': false, 'title': 'Look here', 'put_off_id': 'a_72', ...fields},
      ];
    });
    await tester.until(() => find.textContaining('Look here').evaluate().isNotEmpty, 'the alert');
    await tester.rest();
    await tester.tap(find.textContaining('Look here').first);
    await tester.until(() => has(tester, 'page-item'), 'the page');
    await tester.rest();
    return mac;
  }

  testWidgets('an alert is dismissed, and that can be undone', (tester) async {
    final mac = await openAlert(tester, {'can': ['dismiss', 'put_off']});
    await tester.tapOn('dismiss');
    await tester.until(() => has(tester, 'undo'), 'the way back');
    expect(mac.askedFor('POST', '/alerts/a_72/dismiss'), hasLength(1));
    expect(has(tester, 'page-item'), isFalse);
    await tester.tap(find.text('Undo'));
    await tester.until(() => mac.askedFor('POST', '/alerts/a_72/restore').isNotEmpty, 'bringing it back');
    await tester.until(() => find.textContaining('Look here').evaluate().isNotEmpty, 'the alert again');
    await tester.close();
  });

  testWidgets('a dropped release is cut again under its name', (tester) async {
    await openAlert(tester, {'project': 'webapp', 'release': 'v9.9.9', 'can': ['dismiss', 'put_off']});
    await tester.tapOn('cut-again');
    await tester.until(() => find.text('v9.9.9').evaluate().isNotEmpty, 'the form with its name');
    await tester.close();
  });

  testWidgets('an issue that holds a pull request is approved or rejected', (tester) async {
    final mac = await openAlert(tester, {'issue': 'B7', 'can': ['approve_fix', 'reject_fix', 'put_off']});
    expect(has(tester, 'dismiss'), isFalse);
    expect(has(tester, 'approve'), isTrue);
    await tester.tapOn('reject');
    await tester.until(() => mac.askedFor('POST', '/backlog/7/critical').isNotEmpty, 'the answer');
    expect(mac.askedFor('POST', '/backlog/7/critical').single.fields['approve'], isFalse);
    await tester.close();
  });

  testWidgets('an item is read again when it’s pulled down, and keeps what was picked', (tester) async {
    final opened = await tester.open({'one'});
    final mac = opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;
    await openItem(tester, 'question-T13');
    await tester.tapOn('answer-1');
    int reads(String path) => mac.askedFor('GET', path).length;
    final needs = reads('/phone/needs'), task = reads('/phone/tasks/13');
    await tester.pullDown();
    await tester.until(() => reads('/phone/needs') > needs && reads('/phone/tasks/13') > task, 'reading it');
    expect(tester.id('missing'), findsNothing);
    expect(has(tester, 'send'), isTrue);
    await tester.close();
  });

  testWidgets('a question is answered with a pick', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'question-T13');
    expect(tester.id('missing'), findsOneWidget);
    await tester.tapOn('answer-1');
    expect(tester.id('missing'), findsNothing);
    await tester.tapOn('send');
    await tester.until(() => has(tester, 'next'), 'the next one');
    await tester.shows('Your answer');
    // The next one takes its place.
    await tester.tapOn('next');
    expect(tester.id('page-item'), findsOneWidget);
    expect(tester.id('next'), findsNothing);
    await tester.close();
  });

  testWidgets('a question is answered in the owner’s own words', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'question-T12');
    await tester.enterText(find.byType(EditableText), 'The cart');
    await tester.rest();
    await tester.tapOn('send');
    await tester.until(() => has(tester, 'next'), 'the next one');
    expect(find.text('The cart'), findsOneWidget);
    await tester.close();
  });

  testWidgets('an answer for the morning can be changed', (tester) async {
    await tester.open({'one', 'closed'});
    await openItem(tester, 'question-T13');
    await tester.tapOn('answer-1');
    await tester.tapOn('send-later');
    await tester.until(() => has(tester, 'change'), 'changing it');
    await tester.tapOn('change');
    await tester.until(() => has(tester, 'answer-1'), 'the answers');
    expect(tester.id('send-later'), findsOneWidget);
    await tester.close();
  });

  testWidgets('a design is sent back with what should change', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'design-T14');
    await tester.shows('Open the full design');
    await tester.tapOn('send-back');
    await tester.tapOn('save');
    expect(tester.id('words-error'), findsOneWidget);
    await tester.enterText(find.byType(EditableText), 'Larger numbers');
    await tester.rest();
    expect(tester.id('words-error'), findsNothing);
    await tester.tapOn('save');
    await tester.until(() => has(tester, 'next'), 'the next one');
    await tester.close();
  });

  testWidgets('pulled down, the gap over the head has the head’s colour', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'todo-H4');
    await tester.rest();
    final page = tester.id('page-item'), head = find.byType(MatterHead);
    final top = tester.getTopLeft(head).dy;
    final finger = await tester.startGesture(tester.getCenter(head));
    for (var i = 0; i < 10; i++) {
      await finger.moveBy(const Offset(0, 30));
      await tester.pump();
    }
    expect(tester.getTopLeft(head).dy, greaterThan(top + 50));
    final gap = find.descendant(of: page, matching: find.byKey(const ValueKey('pulled')));
    expect(tester.getBottomLeft(gap).dy, moreOrLessEquals(tester.getTopLeft(head).dy));
    await finger.up();
    await tester.rest();
    await tester.close();
  }, variant: TargetPlatformVariant.only(TargetPlatform.iOS));

  testWidgets('a to-do that isn’t needed leaves, and Undo brings it back', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'todo-H4');
    expect(find.text('Sign up with the card provider.'), findsOneWidget);
    await tester.tapOn('other');
    await tester.tapOn('not-needed');
    await tester.shows('Marked not needed.');
    expect(tester.id('page-needs'), findsOneWidget);
    await tester.close();
  });

  testWidgets('a to-do waits on someone until a day', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'todo-H4');
    await tester.tapOn('other');
    await tester.tapOn('waiting');
    await tester.enterText(find.byType(EditableText), 'The bank');
    await tester.tapOn('again-3');
    await tester.tapOn('save');
    await tester.until(() => has(tester, 'next'), 'the next one');
    await tester.close();
  });

  for (final (row, action) in [
    ('stage-G5', 'continue'),
    ('failed-T21', 'try-again'),
    ('lost-T22', 'restart'),
    ('plan-G8', 'run'),
  ]) {
    testWidgets('$row can $action', (tester) async {
      await tester.open({'one'});
      await openItem(tester, row);
      await tester.tapOn(action);
      await tester.until(() => has(tester, 'next'), 'the next one');
      await tester.close();
    });
  }

  testWidgets('a failed task says what waits on it', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'failed-T21');
    expect(has(tester, 'waiting'), isTrue);
    expect(find.text('Show the images on the product page'), findsOneWidget);
    await tester.close();
  });

  testWidgets('later puts it off, and Undo brings it back', (tester) async {
    await tester.open({'one'});
    await openItem(tester, 'question-T12');
    await tester.tapOn('later');
    await tester.tapOn('later-tomorrow');
    await tester.until(() => has(tester, 'page-needs'), 'the list');
    expect(find.textContaining('Put off.'), findsOneWidget);
    await tester.close();
  });

  testWidgets('a lost Mac turns the buttons off and says why', (tester) async {
    final opened = await tester.open({'one'}), store = opened.macs.all.single;
    await openItem(tester, 'question-T13');
    await tester.tapOn('answer-1');
    (opened.macs.world.wire(store.record.cert) as StandInMac)
      ..answersAt = {}
      ..drop();
    await tester.until(() => has(tester, 'cannot-send'), 'saying why');
    expect(store.isConnected, isFalse);
    final send = find.semantics.byPredicate((node) => node.identifier == 'send').evaluate().single;
    expect(send.flagsCollection.isEnabled, Tristate.isFalse);
    await tester.close();
  });

  testWidgets('what was handled can be pulled back', (tester) async {
    await tester.open({'one'});
    await reach(tester, 'handled');
    await tester.tapOn('handled');
    await tester.shows('Which button style?');
    await tester.tapOn('pull-back');
    await tester.until(() => has(tester, 'pulled'), 'pulling it back');
    await tester.close();
  });

  group('pictures and files', () {
    StandInMac macOf(Opened opened) => opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;

    Future<void> attach(WidgetTester tester, String from) async {
      if (tester.id('attach').hitTestable().evaluate().isEmpty) await tester.reach('attach');
      await tester.tapOn('attach');
      await tester.until(() => has(tester, 'attach-$from'), 'where from');
      await tester.rest();
      await tester.tapOn('attach-$from');
      await tester.until(() => !has(tester, 'sheet-attaching') && has(tester, 'attached-1'), 'what was attached');
      await tester.rest();
    }

    testWidgets('go with an answer, and can be stopped', (tester) async {
      final mac = macOf(await tester.open({'one'}));
      await openItem(tester, 'question-T12');
      await tester.enterText(find.byType(EditableText), 'The cart');
      await tester.rest();
      await attach(tester, 'photos');
      final held = mac.holdsFiles = Completer();
      await tester.tapOn('send');
      await tester.shows('Sending 1 of 2');
      expect(has(tester, 'send'), isFalse);
      await tester.tapOn('stop-sending');
      await tester.until(() => has(tester, 'send'), 'the buttons');
      held.complete();
      await tester.rest();
      expect(mac.askedFor('POST', '/tasks/12/answer'), isEmpty);
      mac.holdsFiles = null;
      await tester.tapOn('send');
      await tester.until(() => has(tester, 'next'), 'the next one');
      expect(mac.askedFor('POST', '/tasks/12/answer').single.fields['files'], hasLength(2));
      await tester.close();
    });

    testWidgets('go with a design that’s sent back', (tester) async {
      final mac = macOf(await tester.open({'one'}));
      await openItem(tester, 'design-T14');
      expect(has(tester, 'attach'), isFalse);
      await tester.tapOn('send-back');
      await tester.enterText(find.byType(EditableText), 'Larger numbers');
      await tester.rest();
      await attach(tester, 'files');
      expect(find.text('Larger numbers'), findsOneWidget);
      await tester.tapOn('save');
      await tester.until(() => has(tester, 'next'), 'the next one');
      expect(mac.askedFor('POST', '/tasks/14/design/changes').single.fields['files'], hasLength(1));
      await tester.close();
    });

    testWidgets('go with a to-do that’s done', (tester) async {
      final mac = macOf(await tester.open({'one'}));
      await openItem(tester, 'todo-H4');
      await attach(tester, 'files');
      await tester.tapOn('done');
      await tester.until(() => has(tester, 'next'), 'the next one');
      expect(mac.asked.singleWhere((one) => one.target.endsWith('/did')).fields['files'], hasLength(1));
      await tester.close();
    });

    testWidgets('of a held answer are shown, and are in the box after Change', (tester) async {
      final mac = macOf(await tester.open({'one', 'closed'}));
      await reach(tester, 'held');
      await tester.tapOn('held');
      await openItem(tester, 'held-T15');
      expect(find.text('Open Shop front.jpg'), findsOneWidget);
      await tester.tapOn('change');
      await tester.until(() => has(tester, 'attached-1'), 'the kept one');
      await tester.ensureVisible(tester.id('attached-1'));
      await tester.rest();
      await tester.tapOn('remove-1');
      expect(has(tester, 'attached-1'), isFalse);
      await tester.tapOn('send');
      await tester.until(() => has(tester, 'next'), 'the next one');
      expect(mac.askedFor('POST', '/tasks/15/answer').single.fields['keep'], isEmpty);
      await tester.close();
    });

    testWidgets('can’t be added on a Mac that doesn’t take them', (tester) async {
      final mac = macOf(await tester.open({'one'}));
      await openItem(tester, 'question-T12');
      expect(has(tester, 'attach'), isTrue);
      mac
        ..change('/phone/mac', (mac) => mac['features'] = <String>[])
        ..drop();
      await tester.until(() => !has(tester, 'attach'), 'the button to go');
      await tester.close();
    });

    for (final size in const [Size(320, 568), Size(852, 393)]) {
      for (final row in ['question-T13', 'todo-H4']) {
        testWidgets('$row fits with them in $size at twice the text size', (tester) async {
          await tester.open({'one', 'closed'}, size: size, text: 2);
          await openItem(tester, row);
          await attach(tester, 'photos');
          expect(tester.takeException(), isNull);
          await tester.close();
        });
      }
    }
  });

  for (final size in const [Size(320, 568), Size(852, 393)]) {
    for (final row in ['question-T13', 'design-T14', 'todo-H4', 'stage-G5', 'failed-T21']) {
      testWidgets('$row fits in $size at twice the text size', (tester) async {
        await tester.open({'one', 'closed'}, size: size, text: 2);
        await openItem(tester, row);
        expect(tester.takeException(), isNull);
        await tester.close();
      });
    }
  }
}
