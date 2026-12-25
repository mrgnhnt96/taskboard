import 'package:clock/clock.dart';
import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/call.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/frame/lost.dart';
import 'package:taskboard_phone/frame/lost_banner.dart';
import 'package:taskboard_phone/frame/root.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/parts/notice.dart';
import 'package:taskboard_phone/screens/macs/face_page.dart';
import 'package:taskboard_phone/stand_in/launch.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/picker.dart';
import 'package:taskboard_phone/start/opened.dart';
import 'package:taskboard_phone/store/mac_face.dart';
import 'package:taskboard_phone/store/mac_store.dart';

import 'app.dart';
import 'support.dart';

void main() {
  StandInMac mac(Opened opened) => opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;
  List<Json> sent(Opened opened, String path) => [for (final one in mac(opened).askedFor('POST', path)) one.fields];

  Future<void> appears(WidgetTester tester, String id) async {
    await tester.until(() => tester.has(id), id);
    await tester.rest();
  }

  Future<Opened> macs(
    WidgetTester tester, {
    Set<String> words = const {'one'},
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await tester.open(words, size: size, text: text);
    await tester.tapOn('macs');
    await appears(tester, 'sheet-macs');
    return opened;
  }

  /// Its own sheet, from its three dots, or from its row when it's the only one.
  Future<void> more(WidgetTester tester, MacStore mac, {required bool isOne}) async {
    final part = isOne ? 'macs.list.mac.row' : 'macs.list.mac.row.open';
    await Scrollable.ensureVisible(tester.element(tester.within('mac-${mac.id}', part)), alignment: 0.5);
    await tester.rest();
    await tester.tapWithin('mac-${mac.id}', part);
    await appears(tester, 'sheet-mac');
  }

  Future<Opened> one(WidgetTester tester, {Set<String> words = const {'one'}}) async {
    final opened = await macs(tester, words: words);
    await more(tester, opened.macs.all.single, isOne: true);
    return opened;
  }

  Future<Opened> three(
    WidgetTester tester, {
    Set<String> words = const {'one'},
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await macs(tester, words: words, size: size, text: text);
    await Scrollable.ensureVisible(tester.element(tester.id('macs.more.three')), alignment: 0.5);
    await tester.rest();
    await tester.tapOn('macs.more.three');
    await appears(tester, 'page-three');
    return opened;
  }

  StandInMac wireOf(Opened opened, MacStore mac) => opened.macs.world.wire(mac.record.cert) as StandInMac;

  /// Changes what it says of itself, and tells the phone.
  void turns(Opened opened, MacStore mac, void Function(Json about) change) {
    final wire = wireOf(opened, mac)..change('/phone/mac', change);
    wire.say('mac', {'mac': wire.answers['${Call.base}/phone/mac']});
  }

  /// What it says of its two limits.
  void uses(Opened opened, MacStore mac, int hours, int week) => turns(opened, mac, (about) {
    about['usage'] = [
      for (final (key, pct) in [('five_hour', hours), ('seven_day', week)]) {'key': key, 'label': key, 'pct': pct},
    ];
  });

  testWidgets('every Mac opens from its three dots, in the same sheet', (tester) async {
    final opened = await macs(tester, words: {'down'});
    final [first, last] = opened.macs.all.toList();
    expect(tester.within('mac-${last.id}', 'macs.list.mac.row'), findsOneWidget);
    final lost = find.descendant(of: tester.id('sheet-macs'), matching: find.text('Can’t reach it', findRichText: true));
    await tester.until(() => lost.evaluate().length == 1, 'losing the second');
    await more(tester, last, isOne: false);
    expect(tester.has('sheet-macs'), isFalse);
    await tester.shows('No answer. It may be asleep or off.');
    await tester.tapOn('sheet-back');
    await appears(tester, 'sheet-macs');
    expect(tester.has('sheet-mac'), isFalse);
    await more(tester, first, isOne: false);
    await tester.shows('2 agents working on 1 goal');
    await tester.shows('Connected');
    await tester.tapOn('sheet-close');
    expect(tester.has('sheet-mac'), isFalse);
    await tester.close();
  });

  testWidgets('VoiceOver goes to the title, and back to what opened it', (tester) async {
    final heard = <int>[];
    tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler<Object?>(SystemChannels.accessibility, (message) async {
      if (message case {'type': 'focus', 'nodeId': final int node}) heard.add(node);
      return null;
    });
    addTearDown(
      () => tester.binding.defaultBinaryMessenger.setMockDecodedMessageHandler<Object?>(SystemChannels.accessibility, null),
    );
    bool hears(Finder finder) => heard.last == tester.getSemantics(finder).id;
    final opened = await macs(tester, words: {});
    final last = opened.macs.all.last;
    await more(tester, last, isOne: false);
    expect(hears(tester.id('sheet-title')), isTrue);
    await tester.tapOn('mac.actions.leave');
    expect(hears(tester.id('sheet-title')), isTrue);
    await tester.tapOn('leave-not');
    expect(hears(tester.id('mac.actions.leave')), isTrue);
    await tester.tapOn('sheet-back');
    expect(hears(tester.within('mac-${last.id}', 'macs.list.mac.row.open')), isTrue);
    await tester.close();
  });

  testWidgets('a row shows only that Mac’s work', (tester) async {
    final opened = await macs(tester, words: {});
    await tester.tapWithin('mac-${opened.macs.all.last.id}', 'macs.list.mac.row');
    expect(tester.has('sheet-macs'), isFalse);
    expect(Frame.read(tester.element(find.byType(Root))).only, opened.macs.all.last);
    await tester.close();
  });

  testWidgets('from Search the sheet only filters', (tester) async {
    await tester.open({});
    await tester.tapOn('search');
    await appears(tester, 'page-search');
    await tester.tapOn('macs');
    await appears(tester, 'sheet-macs');
    expect(tester.has('macs.list.all'), isTrue);
    expect(tester.has('macs.list.mac.row.open'), isFalse);
    expect(tester.has('macs.more'), isFalse);
    await tester.close();
  });

  testWidgets('a limit that’s nearly used is said in the sheet', (tester) async {
    final opened = await macs(tester, words: {});
    final [first, last] = opened.macs.all.toList();
    expect(find.textContaining('of its', findRichText: true), findsNothing);
    uses(opened, first, 41, 80);
    await tester.shows('${first.name} has used 80% of its week');
    uses(opened, first, 86, 91);
    await tester.shows('${first.name} has used 86% of its 5 hours');
    uses(opened, last, 95, 10);
    await tester.shows('2 Macs are near a Claude limit');
    await tester.close();
  });

  testWidgets('hours, usage and alerts are on a page of their own', (tester) async {
    await three(tester);
    await tester.shows('Open now');
    await tester.reach('three.usage');
    await tester.shows('41% used');
    await tester.reach('alert-finished');
    expect(tester.has('mac.connection'), isFalse);
    await tester.tapOn('back');
    expect(tester.has('page-three'), isFalse);
    await tester.close();
  });

  for (final width in const [393.0, 852.0]) {
    testWidgets('VoiceOver reads hours, usage and then alerts at $width wide', (tester) async {
      final semantics = tester.ensureSemantics();
      // So high that all of it is on screen: what isn't has no semantics.
      await three(tester, words: {}, size: Size(width, 2400));
      await tester.until(() => tester.has('three.usage'));
      await tester.rest();
      const parts = {'three.hours', 'three.usage', 'three.alerts'};
      final read = <String>[];
      void listen(SemanticsNode node) {
        if (parts.contains(node.identifier)) read.add(node.identifier);
        node.debugListChildrenInOrder(DebugSemanticsDumpOrder.traversalOrder).forEach(listen);
      }

      listen(tester.binding.renderViews.first.owner!.semanticsOwner!.rootSemanticsNode!);
      expect(read, parts.toList());
      semantics.dispose();
      await tester.close();
    });
  }

  testWidgets('hours are said once while every Mac has the same', (tester) async {
    final opened = await three(tester, words: {});
    final [first, last] = opened.macs.all.toList();
    final span = first.mac!.hours.span!;
    expect(tester.has('three.hours.same'), isTrue);
    expect(find.text(span), findsOneWidget);
    turns(opened, last, (about) {
      about['hours'] = {...about['hours']! as Json, 'span': '7:00 AM to 3:00 PM, every day'};
    });
    await tester.shows('7:00 AM to 3:00 PM, every day');
    expect(tester.has('three.hours.same'), isFalse);
    expect(find.text(span), findsOneWidget);
    await tester.close();
  });

  testWidgets('each Mac has its own hours and alerts', (tester) async {
    final opened = await three(tester, words: {});
    final last = opened.macs.all.last;
    Finder row(String part) => find.descendant(of: tester.id(part), matching: tester.id('mac-${last.id}'));
    await tester.tap(find.descendant(of: row('three.hours'), matching: tester.id('work-tonight')));
    await tester.rest();
    await tester.tapOn('until-2359');
    await tester.until(() => last.mac!.hours.todayUntil == '23:59', 'working on');
    expect(opened.macs.all.first.mac!.hours.todayUntil, isNull);
    await tester.reach('three.alerts');
    await tester.shows('All on');
    final alerts = find.descendant(of: row('three.alerts'), matching: tester.id('three.alerts.mac.row'));
    await tester.ensureVisible(alerts);
    await tester.rest();
    await tester.tap(alerts);
    await appears(tester, 'sheet-alerts');
    await tester.shows('Alerts from ${last.name}');
    await tester.tapOn('alert-finished');
    expect(wireOf(opened, last).askedFor('POST', '/phone/alerts').single.fields['finished'], isFalse);
    expect(sent(opened, '/phone/alerts'), isEmpty);
    await tester.tapOn('sheet-close');
    await tester.close();
  });

  testWidgets('it works on tonight, and stops', (tester) async {
    final opened = await three(tester);
    await tester.reach('work-tonight');
    await tester.tapOn('work-tonight');
    await tester.tapOn('until-2359');
    await tester.shows('Working until midnight');
    expect(sent(opened, '/hours').single['today_until'], '23:59');
    expect(tester.has('work-tonight'), isFalse);
    await tester.tapOn('stop-hours');
    await tester.shows('Open now');
    expect(sent(opened, '/hours').last['today_until'], 'off');
    await tester.close();
  });

  test('a stand-in Mac opens on its own next day, wherever the tests run', () async {
    for (final (at, opens) in [
      (DateTime.utc(2026, 12, 24, 0, 36), '2026-12-24T08:00'),
      (DateTime.utc(2026, 12, 24, 7, 30), '2026-12-25T08:00'),
    ]) {
      final opened = await withClock(Clock.fixed(at), () => standIn({'one', 'closed'}, fixtures));
      expect(mac(opened).heldUntil, opens);
    }
  });

  testWidgets('hours that didn’t change say why, and can be tried again', (tester) async {
    final opened = await three(tester, words: {'one', 'closed'});
    await tester.shows('Closed until 8:00 AM');
    mac(opened).refuses['/tasks/api/hours'] = 'failed';
    await tester.reach('work-tonight');
    await tester.tapOn('work-tonight');
    await tester.tapOn('until-2359');
    await appears(tester, 'hours-failure');
    mac(opened).refuses.clear();
    await tester.tapOn('hours-again');
    await tester.shows('Working until midnight');
    await tester.close();
  });

  testWidgets('an alert is switched off, and moves back when the Mac doesn’t take it', (tester) async {
    final opened = await three(tester);
    await tester.reach('alert-finished');
    await tester.tapOn('alert-finished');
    expect(sent(opened, '/phone/alerts').single['finished'], isFalse);
    mac(opened).refuses['/tasks/api/phone/alerts'] = 'failed';
    await tester.tapOn('alert-broken');
    await appears(tester, 'failure');
    expect(find.textContaining('“Something broke” is still on.', findRichText: true), findsOneWidget);
    mac(opened).refuses.clear();
    await tester.tapOn('again');
    await tester.until(() => sent(opened, '/phone/alerts').length == 3, 'the second try');
    await tester.rest();
    expect(tester.has('failure'), isFalse);
    await tester.close();
  });

  testWidgets('a Mac gets a nickname and a picture, and loses them', (tester) async {
    final opened = await one(tester);
    final store = opened.macs.all.single, own = store.ownName;
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    expect(find.bySemanticsLabel(RegExp('Preview: Question, now, webapp, ')), findsOneWidget);
    await tester.enterText(find.byType(EditableText), 'Work computer upstairs');
    await tester.shows('20 of 20');
    await tester.tapOn('picture-briefcase');
    expect(find.bySemanticsLabel(RegExp('Preview: Question, now, Work computer upstai · webapp, ')), findsOneWidget);
    await tester.enterText(find.byType(EditableText), 'Work ');
    await tester.tapOn('save');
    await appears(tester, 'sheet-mac');
    expect((store.name, store.ownName, store.picture), ('Work', own, const EmojiPicture('💼')));
    await tester.shows('Name and picture');
    await tester.shows(own);
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), '');
    await tester.tapOn('picture-none');
    await tester.tapOn('save');
    await appears(tester, 'sheet-mac');
    expect((store.name, store.picture), (own, null));
    await tester.shows('Name this Mac');
    await tester.close();
  });

  testWidgets('a photo and an emoji of the owner’s own stay to choose from', (tester) async {
    final opened = await one(tester);
    final store = opened.macs.all.single;
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.reach('another-emoji');
    await tester.tapOn('another-emoji');
    await tester.tapOn('choose-photo');
    expect(tester.has('picture-emoji'), isTrue);
    expect(opened.macs.world.shared.names('photos'), isEmpty);
    await tester.tapOn('save');
    await appears(tester, 'sheet-mac');
    final photo = store.picture! as PhotoPicture;
    expect(opened.macs.world.shared.read(photo.file), StandInPicker.picture);
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.reach('picture-rocket');
    await tester.tapOn('picture-rocket');
    expect(tester.has('picture-photo'), isTrue);
    await tester.tapOn('save');
    expect(opened.macs.world.shared.names('photos'), isEmpty);
    await tester.close();
  });

  testWidgets('changes are thrown away only when the owner says so', (tester) async {
    final opened = await one(tester);
    final own = opened.macs.all.single.name;
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.tapOn('cancel');
    await appears(tester, 'sheet-mac');
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), 'Work');
    await tester.tapOn('cancel');
    await appears(tester, 'sheet-discard');
    expect(tester.has('sheet-close'), isFalse);
    await tester.tapOn('keep-editing');
    await tester.shows('Work');
    await tester.tapOn('cancel');
    await tester.tapOn('discard-now');
    await appears(tester, 'sheet-mac');
    expect(opened.macs.all.single.name, own);
    await tester.close();
  });

  testWidgets('its sheet is back after a swipe too', (tester) async {
    final opened = await one(tester);
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    expect(tester.has('sheet-mac'), isFalse);
    await tester.dragFrom(const Offset(4, 400), const Offset(360, 0));
    await tester.rest();
    await appears(tester, 'sheet-mac');
    expect(tester.has('page-face'), isFalse);
    expect(opened.macs.all, hasLength(1));
    await tester.close();
  });

  testWidgets('Macs with the same nickname show their own names too', (tester) async {
    final opened = await macs(tester, words: {});
    final [first, last] = opened.macs.all.toList();
    first.setFace('Work', null);
    await tester.rest();
    await tester.shows('Work');
    expect(find.text('Work (${first.ownName})'), findsNothing);
    await more(tester, last, isOne: false);
    await tester.tapOn('mac.actions.edit');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), 'work');
    await tester.shows('${first.ownName} is already called Work.');
    await tester.tapOn('save');
    await appears(tester, 'sheet-mac');
    await tester.shows('work (${last.ownName})');
    await tester.tapOn('sheet-back');
    await appears(tester, 'sheet-macs');
    await tester.shows('Work (${first.ownName})');
    await tester.shows('work (${last.ownName})');
    await tester.close();
  });

  for (final (size, text) in [
    (const Size(393, 852), 2.0),
    (const Size(852, 393), 1.0),
    (const Size(852, 393), 2.0),
    (const Size(320, 568), 3.0),
  ]) {
    testWidgets('Save stays in reach at $size with letters $text times as large', (tester) async {
      final opened = await tester.open({'one'}, size: size, text: text);
      await tester.until(() => find.byType(Root).evaluate().isNotEmpty, 'the tabs');
      Frame.read(tester.element(find.byType(Root))).push(FacePlace(opened.macs.all.single));
      await appears(tester, 'page-face');
      await tester.reach('another-emoji');
      expect(tester.id('save').hitTestable(), findsOneWidget);
      expect(tester.id('cancel').hitTestable(), findsOneWidget);
      await tester.close();
    });
  }

  testWidgets('disconnecting tells the Mac and closes the sheet', (tester) async {
    final opened = await one(tester);
    await tester.tapOn('mac.actions.leave');
    await appears(tester, 'sheet-leave');
    expect(tester.has('sheet-mac'), isFalse);
    expect(tester.has('sheet-close'), isFalse);
    await tester.tapOn('leave-not');
    await appears(tester, 'sheet-mac');
    await tester.tapOn('mac.actions.leave');
    final gone = mac(opened);
    await tester.tapOn('leave-now');
    await tester.until(() => opened.macs.all.isEmpty, 'forgetting it');
    expect(gone.askedFor('POST', '/phone/leave'), hasLength(1));
    await tester.rest();
    expect(tester.has('sheet-mac'), isFalse);
    await tester.close();
  });

  testWidgets('a Mac that can’t be told is forgotten all the same', (tester) async {
    final opened = await macs(tester, words: {'down'});
    await more(tester, opened.macs.all.last, isOne: false);
    await tester.tapOn('mac.actions.leave');
    await appears(tester, 'cannot-tell');
    await tester.tapOn('leave-now');
    await tester.until(() => opened.macs.all.length == 1, 'forgetting it');
    await tester.rest();
    expect(tester.has('sheet-leave'), isFalse);
    await tester.close();
  });

  testWidgets('from another network, only one with Tailscale is ready', (tester) async {
    await one(tester, words: {'one', 'away'});
    await tester.shows('You’re on another network');
    await tester.shows('Not set up');
    await tester.tapOn('set-up');
    expect(tester.has('sheet-mac'), isFalse);
    await tester.tapOn('sheet-back');
    await appears(tester, 'sheet-mac');
    await tester.close();
  });

  testWidgets('one that’s lost keeps what it last said, and can’t be changed', (tester) async {
    final opened = await three(tester);
    await tester.reach('alert-finished');
    mac(opened)
      ..answersAt = {}
      ..drop();
    await tester.until(() => opened.macs.all.first.isGone, 'losing it');
    await tester.reach('three.hours');
    // A plain line of the page, not the banner other pages have.
    final page = find.descendant(of: tester.id('page-three'), matching: find.byType(LostBanner));
    final notice = find.descendant(of: page, matching: find.byType(Notice));
    expect(tester.widget<Notice>(notice).on, isNull);
    expect(tester.has('lost-again'), isTrue);
    await tester.shows('Open now');
    await tester.tap(tester.id('work-tonight'));
    await tester.rest();
    expect(tester.has('until-2359'), isFalse);
    await tester.reach('three.usage');
    await tester.shows('41% used');
    await tester.reach('alert-finished');
    await tester.tapOn('alert-finished');
    expect(mac(opened).askedFor('POST', '/phone/alerts'), isEmpty);
    await tester.close();
  });

  testWidgets('without Local Network it points to Settings', (tester) async {
    await one(tester, words: {'one', 'denied'});
    await tester.shows('Off for Taskboard');
    expect(tester.has('open-settings'), isTrue);
    await tester.close();
  });

  for (final (name, size, text) in const [
    ('on its side', Size(852, 393), 1.0),
    ('with large text on a small phone', Size(320, 568), 2.5),
  ]) {
    testWidgets('the sheets and the page fit $name', (tester) async {
      final opened = await macs(tester, words: {'two'}, size: size, text: text);
      await more(tester, opened.macs.all.first, isOne: false);
      await Scrollable.ensureVisible(tester.element(tester.id('mac.actions.leave')), alignment: 1);
      await tester.rest();
      await tester.tapOn('mac.actions.leave');
      await appears(tester, 'sheet-leave');
      await tester.close();
      await three(tester, words: {'two'}, size: size, text: text);
      await tester.reach('three.alerts');
      await tester.close();
    });
  }
}
