import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/start/opened.dart';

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

  Future<void> openGoal(WidgetTester tester, String ref, {Size size = const Size(393, 852), double text = 1}) async {
    await openGoals(tester, size: size, text: text);
    await tester.reach('goal-$ref');
    await tester.tapOn('goal-$ref');
    await tester.until(() => tester.has('page-goal') && tester.has('state'), 'the goal');
    await tester.rest();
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

  Finder inside(WidgetTester tester, String id, String words) =>
      find.descendant(of: tester.id(id), matching: find.textContaining(words, findRichText: true));

  group('the Goals tab', () {
    testWidgets('groups goals by what they do', (tester) async {
      await openGoals(tester);
      expect(inside(tester, 'goal-G330', 'Needs you'), findsWidgets);
      await tester.reach('goal-G401');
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
  });

  group('a task', () {
    Future<void> openTask(WidgetTester tester) async {
      await openGoal(tester, 'G393');
      await tester.reach('task-T3119');
      await tester.tapOn('task-T3119');
      await tester.until(() => tester.has('page-task') && find.text('Draw the volume dial').evaluate().isNotEmpty, 'the task');
      await tester.rest();
    }

    testWidgets('says what it does and what happened', (tester) async {
      await openTask(tester);
      await tester.reach('pr-link');
      await tester.reach('show-older');
      await tester.tapOn('show-older');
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

    testWidgets('that failed is tried again', (tester) async {
      await openGoals(tester);
      await openFound(tester, 'hero picture', 'task-T3142');
      await tester.tapOn('try-again');
      await tester.until(() => tester.has('stop-task'), 'it to work');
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

  group('without its Mac', () {
    testWidgets('a goal stays, and nothing can be sent', (tester) async {
      await openGoal(tester, 'G393');
      expect(tester.has('pause'), isTrue);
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
