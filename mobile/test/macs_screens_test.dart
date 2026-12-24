import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/frame/lost.dart';
import 'package:taskboard_phone/frame/root.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/screens/macs/face_page.dart';
import 'package:taskboard_phone/stand_in/launch.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/picker.dart';
import 'package:taskboard_phone/start/opened.dart';
import 'package:taskboard_phone/store/mac_face.dart';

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
    await tester.reach('macs-page');
    await tester.tapOn('macs-page');
    await appears(tester, words.contains('one') ? 'page-mac' : 'page-macs');
    return opened;
  }

  testWidgets('every Mac says how it’s reached and what it’s doing', (tester) async {
    final opened = await macs(tester, words: {'down'});
    await tester.shows('Connected on this network');
    await tester.shows('2 agents working on 1 goal');
    await tester.shows('Can’t reach it');
    await tester.tapOn('mac-${opened.macs.all.last.id}');
    await appears(tester, 'page-mac');
    await tester.shows('No answer. It may be asleep or off.');
    await tester.tapOn('back');
    await appears(tester, 'page-macs');
    await tester.close();
  });

  testWidgets('one Mac opens at once, with its hours, usage and alerts', (tester) async {
    await macs(tester);
    await tester.shows('Same network');
    await tester.shows('Open now');
    await tester.reach('usage');
    await tester.shows('41% used');
    await tester.reach('alert-finished');
    await tester.close();
  });

  testWidgets('it works on tonight, and stops', (tester) async {
    final opened = await macs(tester);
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
    final opened = await macs(tester, words: {'one', 'closed'});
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
    final opened = await macs(tester);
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
    final opened = await macs(tester);
    final store = opened.macs.all.single, own = store.ownName;
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    expect(find.bySemanticsLabel(RegExp('Preview: Question, now, webapp, ')), findsOneWidget);
    await tester.enterText(find.byType(EditableText), 'Work computer upstairs');
    await tester.shows('20 of 20');
    await tester.tapOn('picture-briefcase');
    expect(find.bySemanticsLabel(RegExp('Preview: Question, now, Work computer upstai · webapp, ')), findsOneWidget);
    await tester.enterText(find.byType(EditableText), 'Work ');
    await tester.tapOn('save');
    await appears(tester, 'page-mac');
    expect((store.name, store.ownName, store.picture), ('Work', own, const EmojiPicture('💼')));
    await tester.shows('Edit');
    await tester.shows(own);
    await tester.tapOn('picture');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), '');
    await tester.tapOn('picture-none');
    await tester.tapOn('save');
    await appears(tester, 'page-mac');
    expect((store.name, store.picture), (own, null));
    await tester.shows('Name this Mac');
    await tester.close();
  });

  testWidgets('a photo and an emoji of the owner’s own stay to choose from', (tester) async {
    final opened = await macs(tester);
    final store = opened.macs.all.single;
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    await tester.reach('another-emoji');
    await tester.tapOn('another-emoji');
    await tester.tapOn('choose-photo');
    expect(tester.has('picture-emoji'), isTrue);
    expect(opened.macs.world.shared.names('photos'), isEmpty);
    await tester.tapOn('save');
    await appears(tester, 'page-mac');
    final photo = store.picture! as PhotoPicture;
    expect(opened.macs.world.shared.read(photo.file), StandInPicker.picture);
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    await tester.reach('picture-rocket');
    await tester.tapOn('picture-rocket');
    expect(tester.has('picture-photo'), isTrue);
    await tester.tapOn('save');
    expect(opened.macs.world.shared.names('photos'), isEmpty);
    await tester.close();
  });

  testWidgets('changes are thrown away only when the owner says so', (tester) async {
    final opened = await macs(tester);
    final own = opened.macs.all.single.name;
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    await tester.tapOn('cancel');
    await appears(tester, 'page-mac');
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), 'Work');
    await tester.tapOn('cancel');
    await appears(tester, 'sheet-discard');
    expect(tester.has('sheet-close'), isFalse);
    await tester.tapOn('keep-editing');
    await tester.shows('Work');
    await tester.tapOn('cancel');
    await tester.tapOn('discard-now');
    await appears(tester, 'page-mac');
    expect(opened.macs.all.single.name, own);
    await tester.close();
  });

  testWidgets('Macs with the same nickname show their own names too', (tester) async {
    final opened = await macs(tester, words: {});
    final [first, last] = opened.macs.all.toList();
    first.setFace('Work', null);
    await tester.rest();
    await tester.shows('Work');
    expect(find.text(first.ownName), findsNothing);
    await tester.tapOn('mac-${last.id}');
    await appears(tester, 'page-mac');
    await tester.tapOn('edit');
    await appears(tester, 'page-face');
    await tester.enterText(find.byType(EditableText), 'work');
    await tester.shows('${first.ownName} is already called Work.');
    await tester.tapOn('save');
    await appears(tester, 'page-mac');
    await tester.tapOn('back');
    await appears(tester, 'page-macs');
    await tester.shows(first.ownName);
    await tester.shows(last.ownName);
    await tester.close();
  });

  for (final (size, text) in [
    (const Size(393, 852), 2.0),
    (const Size(852, 393), 1.0),
    (const Size(852, 393), 2.0),
    (const Size(320, 568), 3.0),
  ]) {
    testWidgets('Save stays in reach at $size with letters $text times as large', (tester) async {
      final opened = await macs(tester, size: size, text: text);
      Frame.read(tester.element(find.byType(Root))).push(FacePlace(opened.macs.all.single));
      await appears(tester, 'page-face');
      await tester.reach('another-emoji');
      expect(tester.id('save').hitTestable(), findsOneWidget);
      expect(tester.id('cancel').hitTestable(), findsOneWidget);
      await tester.close();
    });
  }

  testWidgets('disconnecting tells the Mac and closes its page', (tester) async {
    final opened = await macs(tester);
    await tester.reach('disconnect');
    await tester.tapOn('disconnect');
    await appears(tester, 'sheet-leave');
    final gone = mac(opened);
    await tester.tapOn('leave-now');
    await tester.until(() => opened.macs.all.isEmpty, 'forgetting it');
    expect(gone.askedFor('POST', '/phone/leave'), hasLength(1));
    await tester.rest();
    // Its page went away under the one that connects another.
    expect(Frame.read(tester.element(find.byType(Root))).openIn(FrameTab.needs), isEmpty);
    await tester.close();
  });

  testWidgets('a Mac that can’t be told is forgotten all the same', (tester) async {
    final opened = await macs(tester, words: {'down'});
    await tester.tapOn('mac-${opened.macs.all.last.id}');
    await tester.reach('disconnect');
    await tester.tapOn('disconnect');
    await appears(tester, 'cannot-tell');
    await tester.tapOn('leave-now');
    await tester.until(() => opened.macs.all.length == 1, 'forgetting it');
    await appears(tester, 'page-macs');
    await tester.close();
  });

  testWidgets('from another network, only one with Tailscale is ready', (tester) async {
    await macs(tester, words: {'one', 'away'});
    await tester.shows('You’re on another network');
    await tester.shows('Not set up');
    await tester.tapOn('set-up');
    await tester.close();
  });

  testWidgets('one that’s lost keeps what it last said, and can’t be changed', (tester) async {
    final opened = await macs(tester);
    await tester.reach('alert-finished');
    mac(opened)
      ..answersAt = {}
      ..drop();
    await tester.until(() => opened.macs.all.first.isGone, 'losing it');
    await tester.reach('same-network');
    await tester.shows('No answer. It may be asleep or off.');
    await tester.shows('Open now');
    await tester.reach('work-tonight');
    await tester.tapOn('work-tonight');
    expect(tester.has('until-2359'), isFalse);
    await tester.reach('usage');
    await tester.shows('41% used');
    await tester.reach('alert-finished');
    await tester.tapOn('alert-finished');
    expect(mac(opened).askedFor('POST', '/phone/alerts'), isEmpty);
    await tester.close();
  });

  testWidgets('without Local Network it points to Settings', (tester) async {
    await macs(tester, words: {'one', 'denied'});
    await tester.shows('Off for Taskboard');
    expect(tester.has('open-settings'), isTrue);
    await tester.close();
  });

  for (final (name, size, text) in const [
    ('on its side', Size(852, 393), 1.0),
    ('with large text on a small phone', Size(320, 568), 2.5),
  ]) {
    testWidgets('both pages fit $name', (tester) async {
      final opened = await macs(tester, words: {'two'}, size: size, text: text);
      await tester.reach('mac-${opened.macs.all.first.id}', by: 60);
      await tester.tapOn('mac-${opened.macs.all.first.id}');
      await appears(tester, 'page-mac');
      await tester.reach('disconnect');
      await tester.close();
    });
  }
}
