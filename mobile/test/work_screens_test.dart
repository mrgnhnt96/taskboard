import 'dart:ui';

import 'package:flutter/rendering.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/connect/wire.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/parts/goal_thread.dart';
import 'package:taskboard_phone/parts/rows.dart';
import 'package:taskboard_phone/screens/work/goal_page.dart';
import 'package:taskboard_phone/stand_in/busy.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/start/opened.dart';
import 'package:taskboard_phone/theme/ref_links.dart';

import 'app.dart';

void main() {
  /// The Goals tab of a busy Mac.
  Future<Opened> openGoals(WidgetTester tester, {Set<String> words = const {}, Size size = const Size(393, 852), double text = 1}) async {
    final opened = await tester.open({'one', 'busy', ...words}, size: size, text: text);
    await tester.tapOn('tab-goals');
    await tester.until(() => tester.has('goal-G330'), 'the goals');
    await tester.rest();
    return opened;
  }

  Future<Opened> openGoal(
    WidgetTester tester,
    String ref, {
    Set<String> words = const {},
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await openGoals(tester, words: words, size: size, text: text);
    await tester.reach('goal-$ref');
    await tester.tapOn('goal-$ref');
    await tester.until(() => tester.has('page-goal') && tester.has('state'), 'the goal');
    await tester.rest();
    return opened;
  }

  Future<void> openBacklog(WidgetTester tester) async {
    await tester.tapOn('tab-ideas');
    await tester.reach('backlog');
    await tester.tapOn('backlog');
    await tester.until(() => tester.has('issue-B3150'), 'the backlog');
    await tester.rest();
  }

  /// Opens what Search finds, from the page that's open.
  Future<void> openFound(WidgetTester tester, String words, String id) async {
    await tester.tapOn('search');
    await tester.enterText(find.byType(EditableText), words);
    await tester.until(() => tester.has(id), 'the results');
    await tester.rest();
    await tester.tapOn(id);
  }

  /// Shows one kind in Search, whose chip may be off the side of the screen.
  Future<void> show(WidgetTester tester, String id) async {
    await Scrollable.ensureVisible(tester.element(tester.id(id)), alignment: .5);
    await tester.rest();
    await tester.tapOn(id);
  }

  StandInMac macOf(Opened opened) => opened.macs.world.wire(opened.macs.all.single.record.cert) as StandInMac;

  Finder inside(WidgetTester tester, String id, String words) =>
      find.descendant(of: tester.id(id), matching: find.textContaining(words, findRichText: true));

  group('a number in a text', () {
    Future<void> openFooter(WidgetTester tester) async {
      await openGoals(tester);
      await openFound(tester, 'footer', 'task-T3140');
      await tester.until(() => tester.has('detail'), 'the task');
      await tester.rest();
    }

    testWidgets('opens its task or goal, and Back comes back', (tester) async {
      await openFooter(tester);
      await tester.tapWords(inside(tester, 'detail', 'came across'), 'T3142');
      await tester.shows('Shrink the hero picture');
      await tester.tapOn('back');
      await tester.shows('Fix the footer links');
      await tester.tapWords(inside(tester, 'detail', 'came across'), 'G393');
      await tester.until(() => tester.has('page-goal'), 'the goal');
      await tester.shows('Roon remote');
      await tester.close();
    });

    testWidgets('has nowhere to go on its own page', (tester) async {
      await openFooter(tester);
      expect(find.descendant(of: tester.id('about'), matching: find.byType(LinkedText)), findsNothing);
      await tester.close();
    });
  });

  group('the Goals tab', () {
    testWidgets('groups goals by what they do', (tester) async {
      await openGoals(tester);
      expect(inside(tester, 'goal-G330', 'Needs you'), findsWidgets);
      await tester.reach('goal-G401');
      await tester.close();
    });

    testWidgets('says what a goal waits for, however much else waits', (tester) async {
      await openGoals(tester, words: {'flooded'});
      await tester.until(
        () => inside(tester, 'goal-G330', 'Photos for Riverside Library').evaluate().isNotEmpty,
        'what G330 waits for',
      );
      expect(inside(tester, 'goal-G298', 'Link each release to its real tag'), findsWidgets);
      await tester.close();
    });

    testWidgets('shows one project', (tester) async {
      await openGoals(tester);
      await tester.tapOn('filter-project');
      await tester.tapOn('project-roon-bridge');
      await tester.until(() => !tester.has('goal-G330'), 'the filter');
      expect(tester.id('goal-G393'), findsOne);
      await tester.close();
    });
  });

  group('pulled down, it is read again:', () {
    Future<void> rereads(WidgetTester tester, Opened opened, String path) async {
      final mac = macOf(opened), before = mac.askedFor('GET', path).length;
      await tester.pullDown();
      await tester.until(() => mac.askedFor('GET', path).length > before, 'reading $path');
    }

    testWidgets('a goal, on each of its tabs', (tester) async {
      final opened = await openGoal(tester, 'G330');
      for (final tab in ['tasks', 'about', 'attachments']) {
        await tester.tapOn('goal-tab-$tab');
        await rereads(tester, opened, '/phone/goals/330');
      }
      await tester.close();
    });

    testWidgets('a task', (tester) async {
      final opened = await openGoals(tester);
      await openFound(tester, 'footer', 'task-T3140');
      await tester.until(() => tester.has('detail'), 'the task');
      await tester.rest();
      await rereads(tester, opened, '/phone/tasks/3140');
      await tester.close();
    });

    testWidgets('finding a goal’s tasks', (tester) async {
      final opened = await openGoal(tester, 'G330');
      await tester.tapOn('find');
      await tester.shows('100 tasks');
      await rereads(tester, opened, '/phone/tasks');
      await tester.close();
    });
  });

  group('a goal', () {
    testWidgets('opens to its waves, with the done ones folded', (tester) async {
      await openGoal(tester, 'G298');
      expect(tester.id('wave-1'), findsOne);
      expect(tester.id('wave-2'), findsOne);
      expect(find.text('Link each release to its real tag'), findsOne);
      expect(find.text('Read the tags of a project'), findsNothing);
      expect(tester.has('filter'), isFalse, reason: 'seven tasks need no filter');
      await tester.tapOn('wave-1');
      await tester.shows('Read the tags of a project');
      await tester.close();
    });

    testWidgets('says what it waits for, however much else waits', (tester) async {
      await openGoal(tester, 'G330', words: {'flooded'});
      await tester.shows('Which photo should lead the Riverside Library page?');
      await tester.close();
    });

    group('opens the goals of its project', () {
      /// The Goals tab's own list, kept to one project.
      Future<void> showsGoalsOf(WidgetTester tester, String project) async {
        await tester.until(() => tester.id('list-goals').hitTestable().evaluate().isNotEmpty, 'the list');
        await tester.rest();
        expect(tester.id('page-goal').hitTestable(), findsNothing);
        expect(inside(tester, 'filter-project', project), findsOne);
      }

      testWidgets('from the Goals tab', (tester) async {
        await openGoal(tester, 'G393');
        await tester.tapOn('project-goals');
        await showsGoalsOf(tester, 'roon-bridge');
        expect(tester.id('goal-G393').hitTestable(), findsOne);
        expect(tester.has('goal-G330'), isFalse);
        await tester.close();
      });

      testWidgets('from another tab, where its page stays', (tester) async {
        await tester.open({'one', 'busy'});
        await openFound(tester, 'roon', 'goal-G393');
        await tester.tapOn('project-goals');
        await showsGoalsOf(tester, 'roon-bridge');
        expect(tester.id('goal-G393').hitTestable(), findsOne);
        expect(tester.has('goal-G330'), isFalse);
        await tester.tapOn('tab-needs');
        expect(tester.id('page-goal').hitTestable(), findsOne);
        await tester.close();
      });

      const first = 'mac-${StandInMac.first}', second = 'mac-${StandInMac.second}';

      testWidgets('on its own Mac, when both have the project', (tester) async {
        await tester.open({});
        await tester.tapOn('tab-goals');
        await tester.until(() => tester.id('goal-G3').evaluate().length == 2, 'the goals of both');
        await tester.rest();
        await tester.tapWithin(second, 'goal-G3');
        await tester.tapOn('project-goals');
        await showsGoalsOf(tester, 'webapp');
        expect(tester.within(second, 'goal-G3').hitTestable(), findsOne);
        expect(tester.within(first, 'goal-G3'), findsNothing);
        await tester.close();
      });

      testWidgets('on its own Mac, when only another one is shown', (tester) async {
        final opened = await tester.open({});
        await tester.tapOn('tab-goals');
        await tester.until(() => tester.id('goal-G3').evaluate().length == 2, 'the goals of both');
        await tester.tapOn('tab-needs');
        // As Search does, when it looks on every Mac.
        final frame = Frame.read(tester.element(tester.id('list-needs')))
          ..showOnly(opened.macs[StandInMac.first])
          ..push(GoalPlace(StandInMac.second, 'G3'));
        await tester.tapOn('project-goals');
        await showsGoalsOf(tester, 'webapp');
        expect(frame.only?.id, StandInMac.second);
        await tester.until(() => tester.within(second, 'goal-G3').hitTestable().evaluate().isNotEmpty, 'its goals');
        expect(tester.within(first, 'goal-G3'), findsNothing);
        await tester.close();
      });

      testWidgets('with a button large enough for a finger', (tester) async {
        final semantics = tester.ensureSemantics();
        await openGoal(tester, 'G393');
        final line = tester.getRect(tester.id('about')), button = tester.getRect(tester.id('project-goals'));
        expect(line.height, 21, reason: 'the line itself is as high as it was');
        expect(button.width, greaterThanOrEqualTo(44));
        expect(button.height, greaterThanOrEqualTo(44));
        expect(button.top, lessThan(line.top));
        expect(button.bottom, greaterThan(line.bottom));
        // Where the line was before it had a link, and where the thread was.
        expect(line.top - tester.getRect(tester.id('prose')).bottom, 8);
        expect(tester.getRect(find.byType(GoalThread)).top - line.bottom, 16);
        expect(
          tester.getSemantics(tester.id('project-goals')),
          isSemantics(label: 'Goals in roon-bridge', isButton: true, hasTapAction: true),
        );
        // Its edge is outside the line.
        await tester.tapAt(button.bottomCenter - const Offset(0, 2));
        await tester.rest();
        await showsGoalsOf(tester, 'roon-bridge');
        semantics.dispose();
        await tester.close();
      });
    });

    testWidgets('is filtered and set back', (tester) async {
      await openGoal(tester, 'G330');
      await tester.tapOn('filter');
      await tester.tapOn('filter-stuck');
      await tester.until(() => !tester.has('stops-here') && find.text('Photos for Town Baths').evaluate().isNotEmpty);
      expect(find.text('Photos for Riverside Library'), findsNothing);
      // It lasts while another page is open.
      await tester.tapOn('goal-tab-about');
      expect(tester.id('about-outcome'), findsOne);
      await tester.tapOn('goal-tab-tasks');
      expect(find.text('Photos for Riverside Library'), findsNothing);
      await tester.tapOn('filter');
      await tester.tapOn('filter-all');
      await tester.shows('Photos for Riverside Library');
      await tester.close();
    });

    testWidgets('finds a task by name, and Search everywhere takes the words along', (tester) async {
      await openGoal(tester, 'G330');
      await tester.tapOn('find');
      expect(tester.id('page-goal-find'), findsOne);
      await tester.enterText(find.byType(EditableText), 'town');
      await tester.shows('Photos for Town Baths');
      await tester.enterText(find.byType(EditableText), 'zebra');
      await tester.until(() => tester.has('goal-find-none'), 'no match');
      await tester.tapOn('search-everything');
      expect(tester.id('page-search'), findsOne);
      expect(find.text('zebra'), findsOne);
      await tester.close();
    });

    testWidgets('pauses, and carries on with Face ID', (tester) async {
      await openGoal(tester, 'G393');
      await tester.tapOn('pause');
      await tester.until(() => tester.has('resume'), 'Resume');
      await tester.tapOn('resume');
      await tester.until(() => tester.has('pause'), 'Pause');
      await tester.close();
    });

    testWidgets('that waits can run now or at a set time', (tester) async {
      await openGoal(tester, 'G401');
      await tester.tapOn('run-later');
      await tester.until(() => tester.has('sheet-start-time'), 'the sheet');
      await tester.tapOn('start-tonight');
      await tester.until(() => !tester.has('sheet-start-time'), 'the sheet to close');
      await tester.tapOn('run');
      await tester.until(() => tester.has('pause'), 'it to run');
      await tester.close();
    });

    testWidgets('stops everything once that’s sure', (tester) async {
      await openGoal(tester, 'G393');
      await tester.tapOn('stop-all');
      await tester.tapOn('stop-now');
      await tester.until(() => find.textContaining('Stopped').evaluate().isNotEmpty, 'it to stop');
      await tester.close();
    });

    testWidgets('says when its stop hasn’t happened', (tester) async {
      final busy = macOf(await openGoal(tester, 'G393', words: {'asks'})).busy!;
      await tester.tapOn('stop-all');
      await tester.tapOn('stop-now');
      await tester.until(() => tester.has('stop-asking') && tester.has('resume'), 'Midna to ask');
      busy.change('T3119', {
        'stop': {'asking': false, 'words': 'Not stopped. You said no in Midna.'},
      });
      await tester.until(() => tester.has('not-stopped'), 'the answer');
      await tester.tapOn('stop-again');
      await tester.until(() => tester.has('stop-asking'), 'Midna to ask again');
      await tester.close();
    });
  });

  group('a task', () {
    Future<Opened> openTask(WidgetTester tester, {Set<String> words = const {}}) async {
      final opened = await openGoal(tester, 'G393', words: words);
      await tester.reach('task-T3119');
      await tester.tapOn('task-T3119');
      await tester.until(() => tester.has('page-task') && find.text('Draw the volume dial').evaluate().isNotEmpty, 'the task');
      await tester.rest();
      return opened;
    }

    testWidgets('says what it does and what happened', (tester) async {
      await openTask(tester);
      await tester.reach('pr-link');
      await tester.reach('show-older');
      await show(tester, 'show-older');
      await tester.close();
    });

    testWidgets('shows what an agent wrote without its marks', (tester) async {
      await openTask(tester);
      await tester.reach('show-older');
      Finder words(String text) => find.textContaining(text, findRichText: true);
      expect(words('The check with VoiceOver hasn’t been run yet, so it isn’t finished.\n• flutter test passes'), findsWidgets);
      expect(words('**'), findsNothing);
      expect(words('`'), findsNothing);
      await tester.close();
    });

    testWidgets('is stopped and goes on', (tester) async {
      await openTask(tester);
      await tester.tapOn('stop-task');
      await tester.tapOn('stop-now');
      await tester.until(() => tester.has('resume'), 'Resume');
      await tester.tapOn('resume');
      await tester.until(() => tester.has('stop-task'), 'it to work');
      await tester.close();
    });

    testWidgets('says when its stop hasn’t happened, and sends it again', (tester) async {
      final busy = macOf(await openTask(tester, words: {'asks'})).busy!;
      await tester.tapOn('stop-task');
      await tester.tapOn('stop-now');
      await tester.until(() => tester.has('stop-asking'), 'Midna to ask');
      expect(tester.has('stop-task'), isTrue, reason: 'its agent still works');
      await tester.tapOn('stop-task');
      expect(tester.has('stop-now'), isFalse, reason: 'it’s asked already');
      busy.change('T3119', {
        'stop': {'asking': false, 'words': 'Not stopped. You said no in Midna.'},
      });
      await tester.shows('Not stopped. You said no in Midna.');
      await tester.tapOn('stop-again');
      await tester.until(() => tester.has('stop-asking'), 'Midna to ask again');
      busy.change('T3119', {'status': 'queued', 'stopped': true, 'stop': null});
      await tester.until(() => tester.has('resume') && !tester.has('stop-asking'), 'it to stop');
      await tester.close();
    });

    testWidgets('that failed is tried again', (tester) async {
      await openGoals(tester);
      await openFound(tester, 'hero picture', 'task-T3142');
      await tester.tapOn('try-again');
      await tester.until(() => tester.has('stop-task'), 'it to work');
      await tester.close();
    });

    testWidgets('whose terminal closed is restarted, with nothing in Needs me', (tester) async {
      await openGoals(tester);
      await openFound(tester, 'Photos for Town', 'task-T2054');
      await tester.until(() => tester.has('restart'), 'Restart');
      expect(tester.has('answer'), isFalse);
      await tester.tapOn('restart');
      await tester.until(() => tester.has('stop-task'), 'it to work');
      await tester.close();
    });
  });

  group('what’s attached', () {
    const channel = MethodChannel('com.mrgnhnt.taskboard/phone');

    Future<(StandInMac, List<MethodCall>)> openAttached(WidgetTester tester) async {
      final calls = <MethodCall>[];
      tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (call) async {
        calls.add(call);
        return call.method == 'show' ? true : null;
      });
      addTearDown(() => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));
      final opened = await openGoals(tester);
      await tester.reach('goal-G330');
      await tester.tapOn('goal-G330');
      await tester.until(() => tester.has('goal-tab-attachments'), 'the goal');
      await tester.tapOn('goal-tab-attachments');
      await tester.shows('Checkout with a card');
      await tester.rest();
      return (macOf(opened), calls);
    }

    testWidgets('opens: a link in the browser, a file over the app', (tester) async {
      final (mac, calls) = await openAttached(tester);
      mac.files['/tasks/files/12'] = Answer(200, {'Content-Type': 'image/png'}, [1, 2, 3]);
      await tester.tap(find.text('Volume dial'));
      await tester.until(() => calls.any((call) => call.method == 'open'), 'the browser');
      expect(calls.last.arguments, 'https://claude.ai/artifact/example');
      await tester.tap(find.text('Checkout with a card'));
      await tester.until(() => calls.any((call) => call.method == 'show'), 'the file');
      expect(calls.last.arguments, {
        'data': [1, 2, 3],
        'title': 'Checkout with a card',
        'mime': 'image/png',
      });
      await tester.close();
    });

    testWidgets('that’s too big is left for the Mac, and a file that’s gone can be tried again', (tester) async {
      final (mac, calls) = await openAttached(tester);
      mac.refuses['/tasks/files/12'] = 'too_big';
      await tester.tap(find.text('Checkout with a card'));
      await tester.until(() => tester.has('file-trouble'), 'why not');
      expect(find.textContaining('Too big to open here'), findsOneWidget);
      expect(tester.has('open-again'), isFalse);

      mac.refuses['/tasks/files/12'] = 'not_found';
      await tester.tap(find.text('Checkout with a card'));
      await tester.until(() => tester.has('open-again'), 'Open again');
      mac.refuses.clear();
      mac.files['/tasks/files/12'] = Answer(200, {'Content-Type': 'image/png'}, [1, 2, 3]);
      await tester.tapOn('open-again');
      await tester.until(() => calls.any((call) => call.method == 'show'), 'the file');
      await tester.rest();
      expect(tester.has('file-trouble'), isFalse);
      await tester.close();
    });
  });

  group('the backlog', () {
    testWidgets('drops an item and takes it back', (tester) async {
      await openGoals(tester);
      await openBacklog(tester);
      await tester.drag(tester.id('issue-B3150').first, const Offset(-160, 0));
      await tester.rest();
      await tester.tapOn('issue-B3150-drop');
      await tester.until(() => !tester.has('issue-B3150'), 'it to go');
      await tester.tapOn('undo-act');
      await tester.until(() => tester.has('issue-B3150'), 'it to come back');
      await tester.close();
    });

    testWidgets('starts an item as a task', (tester) async {
      await openGoals(tester);
      await openBacklog(tester);
      await tester.tapOn('issue-B3150');
      await tester.until(() => tester.has('page-issue'), 'the item');
      await tester.tapOn('start');
      await tester.until(() => tester.has('open-task'), 'its task');
      await tester.tapOn('open-task');
      await tester.until(() => tester.has('page-task'), 'the task');
      await tester.close();
    });
  });

  group('search', () {
    testWidgets('finds each kind, shows more, and remembers the words', (tester) async {
      await openGoals(tester);
      await tester.tapOn('search');
      await tester.enterText(find.byType(EditableText), 'photo');
      await tester.until(() => tester.has('search-tasks'), 'the results');
      await tester.rest();
      expect(find.textContaining('Photos for'), findsNWidgets(3));
      await tester.reach('more-tasks');
      await tester.tapOn('more-tasks');
      expect(tester.has('more-tasks'), isFalse);
      await tester.reach('issue-B3149');
      await tester.tapOn('issue-B3149');
      await tester.until(() => tester.has('page-issue'), 'the item');
      await tester.tapOn('back');
      expect(find.text('photo'), findsOne);
      await tester.tapOn('search-clear');
      await tester.until(() => tester.has('recent-0'), 'what was searched before');
      await tester.close();
    });

    testWidgets('says which tasks are working, failed and done, as their Mac does', (tester) async {
      final busy = macOf(await openGoals(tester)).busy!;
      final working = busy.first('G330', 'working'), failed = busy.first('G330', 'stuck'), done = busy.first('G330', 'done');
      for (final (ref, words) in [(working, 'Working'), (failed, 'Failed'), (done, 'Done')]) {
        busy.change(ref, {'title': 'Sorted $ref'});
        await tester.tapOn('search');
        await tester.enterText(find.byType(EditableText), 'Sorted $ref');
        await tester.until(() => tester.has('task-$ref'), 'the result');
        expect(inside(tester, 'task-$ref', words), findsOne);
        await tester.tapOn('back');
      }
      await tester.close();
    });

    testWidgets('shows one kind when its chip is on, and all of them again', (tester) async {
      await openGoals(tester);
      await tester.tapOn('search');
      await tester.enterText(find.byType(EditableText), 'photo');
      await tester.until(() => tester.has('search-tasks'), 'the results');
      await tester.rest();
      expect(tester.has('more-tasks'), isTrue);
      await show(tester, 'show-tasks');
      expect(find.textContaining('Photos for'), findsAtLeast(4));
      expect(tester.has('more-tasks'), isFalse);
      expect(tester.has('issue-B3149'), isFalse);
      await show(tester, 'show-backlog');
      expect(tester.has('issue-B3149'), isTrue);
      expect(tester.has('search-tasks'), isFalse);
      await tester.tapOn('issue-B3149');
      await tester.until(() => tester.has('page-issue'), 'the item');
      await tester.tapOn('back');
      expect(tester.has('search-tasks'), isFalse);
      await tester.enterText(find.byType(EditableText), 'hero picture');
      await tester.until(() => tester.has('search-none'), 'no match');
      expect(find.text('Nothing in Backlog matches “hero picture”'), findsOne);
      await show(tester, 'show-all');
      expect(tester.has('task-T3142'), isTrue);
      await tester.close();
    });

    testWidgets('a sideways swipe over the chips leaves the keyboard up', (tester) async {
      await openGoals(tester, size: const Size(320, 568));
      await tester.tapOn('search');
      final words = tester.widget<EditableText>(find.byType(EditableText)).focusNode;
      expect(words.hasFocus, isTrue);
      await tester.drag(tester.id('show-tasks'), const Offset(-200, 0));
      await tester.rest();
      expect(words.hasFocus, isTrue);
      await show(tester, 'show-ideas');
      expect(words.hasFocus, isTrue);
      await tester.close();
    });

    testWidgets('says when nothing matches, and leads to Releases for a version', (tester) async {
      await openGoals(tester);
      await tester.tapOn('search');
      await tester.enterText(find.byType(EditableText), 'v9.9');
      await tester.until(() => tester.has('search-none'), 'no match');
      await tester.tapOn('search-releases');
      expect(tester.id('page-releases'), findsOne);
      await tester.close();
    });
  });

  group('while a goal is open', () {
    /// The goal of a hundred with only its failed and stopped tasks.
    Future<Busy> openStuck(WidgetTester tester) async {
      final opened = await openGoals(tester);
      await tester.reach('goal-G330');
      await tester.tapOn('goal-G330');
      await tester.tapOn('filter');
      await tester.tapOn('filter-stuck');
      await tester.shows('Photos for Eastgate School');
      return macOf(opened).busy!;
    }

    testWidgets('a task that moves on leaves the filter a little later, and the count changes at once', (tester) async {
      final busy = await openStuck(tester);
      expect(inside(tester, 'filter', '2'), findsOne);
      busy.change(busy.first('G330', 'stuck'), {'failed': false, 'status': 'working', 'latest': 'Found the folder.'});
      await tester.until(() => inside(tester, 'filter', '1').evaluate().isNotEmpty, 'the count');
      expect(find.text('Photos for Eastgate School'), findsOne);
      await tester.until(() => find.text('Photos for Eastgate School').evaluate().isEmpty, 'it to leave');
      await tester.close();
    });

    testWidgets('a task that fails joins the filter', (tester) async {
      final busy = await openStuck(tester);
      final failed = busy.first('G330', 'working');
      busy.change(failed, {'failed': true, 'status': 'done', 'latest': 'No photos.'});
      await tester.until(() => inside(tester, 'filter', '3').evaluate().isNotEmpty, 'the count');
      await tester.reach('task-$failed');
      await tester.close();
    });

    testWidgets('a lost Mac leaves the page, and turns off what can’t be sent', (tester) async {
      final opened = await openGoals(tester), store = opened.macs.all.single;
      await tester.reach('goal-G393');
      await tester.tapOn('goal-G393');
      await tester.until(() => tester.has('pause'), 'Pause');
      macOf(opened)
        ..answersAt = {}
        ..drop();
      await tester.until(() => tester.has('cannot-send'), 'saying why');
      expect(store.isConnected, isFalse);
      final pause = find.semantics.byPredicate((node) => node.identifier == 'pause').evaluate().single;
      expect(pause.flagsCollection.isEnabled, Tristate.isFalse);
      expect(find.text('Draw the volume dial'), findsOne);
      await tester.close();
    });

    testWidgets('a goal never opened before says nothing was read while its Mac is lost', (tester) async {
      final opened = await openGoals(tester), mac = macOf(opened), answersAt = mac.answersAt;
      await tester.reach('goal-G393');
      mac
        ..answersAt = {}
        ..drop();
      await tester.until(() => tester.has('lost'), 'the banner');
      await tester.tapOn('goal-G393');
      await tester.until(() => tester.has('unread'), 'saying so');
      expect(find.byType(SkeletonRows).hitTestable(), findsNothing);
      expect(find.textContaining('Lost connection to Studio.').hitTestable(), findsOne);
      mac.answersAt = answersAt;
      await tester.tapOn('lost-again');
      await tester.until(() => tester.has('pause'), 'the goal');
      expect(tester.has('unread'), isFalse);
      await tester.close();
    });

    testWidgets('a refusal says why, and the goal stays as it was', (tester) async {
      final opened = await openGoals(tester);
      await tester.reach('goal-G393');
      await tester.tapOn('goal-G393');
      macOf(opened).refuses['/tasks/api/goals/393'] = 'conflict';
      await tester.tapOn('pause');
      await tester.until(() => tester.has('failure'), 'the reason');
      expect(tester.has('pause'), isTrue);
      await tester.close();
    });
  });

  testWidgets('folded text is its first paragraph, with the button straight under it', (tester) async {
    await openGoals(tester);
    await openFound(tester, 'dial', 'task-T3119');
    await tester.until(() => tester.has('read-detail'), 'the task');
    await tester.rest();
    final words = inside(tester, 'detail', 'round dial'), rest = inside(tester, 'detail', 'VoiceOver reads');
    expect(rest, findsNothing);
    final paragraph = tester.renderObject<RenderParagraph>(find.descendant(of: words, matching: find.byType(RichText), matchRoot: true));
    expect(paragraph.text.toPlainText(), endsWith('in the middle.'));
    expect(tester.getTopLeft(tester.id('read-detail')).dy, closeTo(tester.getBottomLeft(words).dy, 1));
    await tester.tapOn('read-detail');
    await tester.until(() => rest.evaluate().isNotEmpty, 'the rest');
    expect(tester.has('read-detail'), isFalse);
    await tester.close();
  });

  testWidgets('a Mac that can’t count a goal’s tasks has no filter', (tester) async {
    final opened = await tester.open({'one', 'busy'});
    macOf(opened)
      ..change('/phone/mac', (mac) => mac['features'] = <String>[])
      ..drop();
    await tester.until(() => opened.macs.all.single.mac!.features.isEmpty);
    await tester.tapOn('tab-goals');
    await tester.reach('goal-G330');
    await tester.tapOn('goal-G330');
    await tester.shows('Photos for Eastgate School');
    expect(tester.has('filter'), isFalse);
    await tester.close();
  });

  group('on its side', () {
    const size = Size(852, 393);

    testWidgets("a goal's tabs start where its tasks do", (tester) async {
      tester.view.padding = FakeViewPadding(left: 59 * tester.view.devicePixelRatio, right: 59 * tester.view.devicePixelRatio);
      addTearDown(tester.view.resetPadding);
      await openGoal(tester, 'G298', size: size);
      final heading = tester.getRect(find.textContaining('Wave 1').first).left;
      expect(tester.getRect(find.text('Tasks')).left, closeTo(heading, 1));
      expect(tester.getSize(find.byType(GoalThread)).width, size.width);
      await tester.close();
    });

    testWidgets('with the keyboard up, what Search finds is a line each', (tester) async {
      await openGoals(tester, size: size);
      await tester.tapOn('search');
      await tester.enterText(find.byType(EditableText), 'hero picture');
      await tester.until(() => tester.has('task-T3142'), 'the results');
      await tester.rest();
      final row = find.bySemanticsIdentifier('task-T3142');
      expect(tester.getSize(row).height, greaterThan(50));
      tester.view.viewInsets = FakeViewPadding(bottom: 200 * tester.view.devicePixelRatio);
      addTearDown(tester.view.resetViewInsets);
      await tester.rest();
      expect(tester.getSize(row).height, 44);
      await tester.close();
    });
  });

  // Nothing overflows, whatever the phone and the text size.
  for (final (size, text) in const [(Size(320, 568), 1.0), (Size(320, 568), 2.0), (Size(852, 393), 1.0), (Size(852, 393), 2.0)]) {
    for (final ref in ['G330', 'G298', 'G401']) {
      testWidgets('$ref fits in $size at $text', (tester) async {
        await openGoal(tester, ref, size: size, text: text);
        for (var i = 0; i < 8; i++) {
          await tester.drag(find.byType(Scrollable).hitTestable().first, const Offset(0, -240), warnIfMissed: false);
          await tester.rest();
        }
        await tester.close();
      });
    }
    testWidgets('a task, an item and search fit in $size at $text', (tester) async {
      await openGoals(tester, size: size, text: text);
      await openFound(tester, 'hero picture', 'task-T3142');
      await tester.until(() => tester.has('page-task'), 'the task');
      await tester.rest();
      await tester.tapOn('back');
      await tester.tapOn('back');
      await openBacklog(tester);
      await tester.reach('issue-B3149');
      await tester.tapOn('issue-B3149');
      await tester.tapOn('search');
      await tester.enterText(find.byType(EditableText), 'photo');
      await tester.until(() => tester.has('search-backlog') || tester.has('search-tasks'), 'the results');
      await tester.rest();
      await tester.close();
    });
  }
}
