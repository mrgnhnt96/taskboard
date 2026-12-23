import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/start/opened.dart';

import 'app.dart';

void main() {
  StandInMac mac(Opened opened) => opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;
  List<Json> sent(Opened opened, String path) => [for (final one in mac(opened).askedFor('POST', path)) one.fields];

  Future<void> appears(WidgetTester tester, String id) async {
    await tester.until(() => tester.has(id), id);
    await tester.rest();
  }

  Future<Opened> releases(
    WidgetTester tester, {
    Set<String> words = const {'one', 'busy'},
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await tester.open(words, size: size, text: text);
    await tester.tapOn('tab-goals');
    await tester.tapOn('releases');
    await appears(tester, 'page-releases');
    await tester.until(() => tester.has('release-v1.3.0') || tester.has('next-release'), 'the releases');
    await tester.rest();
    return opened;
  }

  Future<void> choose(WidgetTester tester, Opened opened, String project) async {
    await tester.reach('release-project');
    await tester.tapOn('release-project');
    await tester.reach('release-of-${opened.macs.all.first.id}-$project', by: 60);
    await tester.tapOn('release-of-${opened.macs.all.first.id}-$project');
  }

  testWidgets('what isn’t released yet, what’s in progress and what came out', (tester) async {
    final opened = await releases(tester);
    await tester.shows('In progress');
    expect(find.text('v1.3.0'), findsOneWidget);
    expect(find.textContaining('Waiting for A new studio site', findRichText: true), findsOneWidget);
    await choose(tester, opened, 'taskboard');
    await tester.shows('9 changes since v2.4.1');
    await tester.reach('unreleased');
    await tester.reach('show-all-work');
    await tester.tapOn('show-all-work');
    await tester.reach('work-T4220');
    await tester.reach('release-v2.3.1');
    await tester.close();
  });

  testWidgets('back goes to the goals', (tester) async {
    await releases(tester);
    await tester.tapOn('back');
    await tester.until(() => !tester.has('page-releases'), 'the goals');
    await tester.close();
  });

  testWidgets('a release is cut behind Face ID and followed until it’s out', (tester) async {
    final opened = await releases(tester);
    await choose(tester, opened, 'taskboard');
    await tester.reach('cut');
    await tester.tapOn('cut');
    await appears(tester, 'page-cut');
    await tester.shows('Cut v2.4.2');
    await tester.enterText(find.byType(EditableText).at(1), 'Cards can be any width.');
    await tester.rest();
    await tester.tapOn('cut-now');
    await appears(tester, 'page-release');
    expect(tester.has('page-cut'), isFalse);
    final asked = mac(opened).askedFor('POST', '/releases').single;
    expect(asked.face, isTrue);
    expect(asked.fields..remove('request_id'), {
      'name': 'v2.4.2',
      'project': 'taskboard',
      'notes': 'Cards can be any width.',
      'now': true,
    });
    await appears(tester, 'log');
    await tester.until(() => tester.has('open-page'), 'coming out');
    expect(find.text('Cards can be any width.'), findsOneWidget);
    await tester.tapOn('back');
    await tester.shows('Everything finished is out in v2.4.2');
    await tester.close();
  });

  testWidgets('a cut can wait for a goal, and is set again when cancelling it is undone', (tester) async {
    final opened = await releases(tester);
    await choose(tester, opened, 'taskboard');
    await tester.reach('cut');
    await tester.tapOn('cut');
    await appears(tester, 'when-goals');
    await tester.tapOn('when-goals');
    await tester.tapOn('cut-now');
    await appears(tester, 'no-goal');
    expect(sent(opened, '/releases'), isEmpty);
    await tester.reach('after-G298');
    await tester.tapOn('after-G298');
    await tester.tapOn('cut-now');
    await appears(tester, 'cancel-cut');
    expect(sent(opened, '/releases').single['after'], ['G298']);
    await tester.tapOn('cancel-cut');
    await appears(tester, 'undo');
    expect(tester.has('page-release'), isFalse);
    expect(sent(opened, '/releases/pending/cancel').single['project'], 'taskboard');
    await tester.tapOn('undo-act');
    await tester.until(() => sent(opened, '/releases').length == 2, 'cutting it again');
    expect(sent(opened, '/releases').last['after'], ['G298']);
    await tester.close();
  });

  testWidgets('one that failed says why and is cut again under its name', (tester) async {
    final opened = await releases(tester);
    await tester.tapOn('release-v1.3.0');
    await appears(tester, 'why');
    await tester.shows('The upload step timed out.');
    await tester.tapOn('cut-again');
    await appears(tester, 'page-cut');
    await tester.shows('Cut v1.3.0');
    expect(find.text('Rooms can be grouped.'), findsWidgets);
    mac(opened).refuses['/tasks/api/releases'] = 'failed';
    await tester.tapOn('cut-now');
    await appears(tester, 'failure');
    mac(opened).refuses.clear();
    await tester.tapOn('again');
    await appears(tester, 'page-release');
    expect(sent(opened, '/releases').last['name'], 'v1.3.0');
    // The page of the one that failed doesn't stay under it.
    await tester.rest();
    await tester.tapOn('back');
    await tester.rest();
    expect(tester.has('page-release'), isFalse);
    await tester.close();
  });

  testWidgets('a name that’s out already isn’t sent', (tester) async {
    final opened = await releases(tester);
    await choose(tester, opened, 'taskboard');
    await tester.reach('cut');
    await tester.tapOn('cut');
    await tester.shows('Cut v2.4.2');
    await tester.enterText(find.byType(EditableText).first, 'v2.4.1');
    await tester.rest();
    await tester.tapOn('cut-now');
    await tester.shows('v2.4.1 is already out. Pick another name.');
    expect(sent(opened, '/releases'), isEmpty);
    await tester.close();
  });

  testWidgets('nothing is cut while the Mac can’t be reached', (tester) async {
    final opened = await releases(tester);
    await tester.tapOn('release-v3.2');
    await appears(tester, 'cancel-cut');
    mac(opened)
      ..answersAt = {}
      ..drop();
    await appears(tester, 'cannot-send');
    await tester.tapOn('cancel-cut');
    expect(tester.has('undo'), isFalse);
    await tester.close();
  });

  for (final (name, size, text) in const [
    ('on its side', Size(852, 393), 1.0),
    ('with large text on a small phone', Size(320, 568), 2.5),
  ]) {
    testWidgets('every page fits $name', (tester) async {
      final opened = await releases(tester, words: {'busy'}, size: size, text: text);
      await choose(tester, opened, 'taskboard');
      await tester.reach('cut');
      await tester.tapOn('cut');
      await appears(tester, 'page-cut');
      await tester.tapOn('cancel');
      await tester.reach('release-v1.3.0', by: -120);
      await tester.tapOn('release-v1.3.0');
      await appears(tester, 'page-release');
      await tester.close();
    });
  }
}
