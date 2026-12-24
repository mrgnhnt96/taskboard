import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/call.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/frame/root.dart';
import 'package:taskboard_phone/frame/scroll_area.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/parts/buttons.dart';
import 'package:taskboard_phone/parts/rows.dart';
import 'package:taskboard_phone/screens/ideas/idea_page.dart';
import 'package:taskboard_phone/screens/plan/plan_page.dart';
import 'package:taskboard_phone/screens/releases/release_page.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/start/opened.dart';

import 'app.dart';

void main() {
  bool has(WidgetTester tester, String id) => tester.id(id).evaluate().isNotEmpty;

  Future<void> appears(WidgetTester tester, String id) async {
    await tester.until(() => has(tester, id), id);
    await tester.rest();
  }

  Future<void> leaves(WidgetTester tester, String id) async {
    await tester.until(() => !has(tester, id), '$id leaving');
    await tester.rest();
  }

  /// Scrolls the page until it's there.
  Future<void> reach(WidgetTester tester, String id) async {
    final page = find.descendant(of: find.byType(ScrollArea).last, matching: find.byType(Scrollable)).first;
    await tester.scrollUntilVisible(tester.id(id), 120, scrollable: page, maxScrolls: 200);
    await tester.ensureVisible(tester.id(id).first);
    await tester.rest();
  }

  StandInMac mac(Opened opened) => opened.macs.world.wire(opened.macs.all.first.record.cert) as StandInMac;
  List<Json> sent(Opened opened, String path) => [for (final one in mac(opened).askedFor('POST', path)) one.fields];

  Future<Opened> compose(
    WidgetTester tester,
    String thing, {
    Set<String> words = const {'one'},
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await tester.open(words, size: size, text: text);
    await tester.until(() => opened.macs.all.first.isConnected, 'connecting');
    await tester.tapOn('new');
    await tester.until(() => tester.id('new-$thing').evaluate().isNotEmpty, 'the menu');
    // With large letters the menu scrolls.
    await tester.ensureVisible(tester.id('new-$thing'));
    await tester.rest();
    await tester.tapOn('new-$thing');
    await appears(tester, 'page-new-$thing');
    return opened;
  }

  Future<void> write(WidgetTester tester, String words, {int field = 0}) async {
    await tester.enterText(find.byType(EditableText).at(field), words);
    await tester.rest();
  }

  Future<void> planned(WidgetTester tester, String words) async {
    await write(tester, words);
    await tester.tapOn('send');
    await appears(tester, 'page-plan');
  }

  Future<Opened> openIdea(
    WidgetTester tester,
    String ref, {
    Size size = const Size(393, 852),
    double text = 1,
  }) async {
    final opened = await tester.open({'one'}, size: size, text: text);
    await tester.tapOn('tab-ideas');
    await tester.until(() => has(tester, 'idea-I41'), 'the ideas');
    await reach(tester, 'idea-$ref');
    await tester.tapOn('idea-$ref');
    await appears(tester, 'page-idea');
    return opened;
  }

  for (final (name, id, title, place) in [
    ('an idea', 'idea', 'Show the week as a strip of days', (String mac) => IdeaPlace(mac, 'I41')),
    ('a plan', 'plan', 'Gift cards', (String mac) => PlanPlace.of(mac, 'G3')),
    ('a release', 'release', 'v2.4.0', (String mac) => ReleasePlace(mac, ref: 'R9')),
  ]) {
    testWidgets('$name never opened before says nothing was read while its Mac is lost', (tester) async {
      final opened = await tester.open({'one'}), studio = mac(opened), answersAt = studio.answersAt;
      await tester.until(() => opened.macs.all.first.isConnected, 'connecting');
      studio
        ..answersAt = {}
        ..drop();
      await appears(tester, 'lost');
      Frame.read(tester.element(find.byType(Root))).push(place(studio.id));
      await appears(tester, 'page-$id');
      await appears(tester, 'unread');
      expect(find.byType(SkeletonRows).hitTestable(), findsNothing);
      expect(find.textContaining('Lost connection to Studio.').hitTestable(), findsOne);
      studio.answersAt = answersAt;
      await tester.tap(tester.id('lost-again').hitTestable());
      var saidGone = false;
      await tester.until(() {
        saidGone |= has(tester, 'gone');
        return find.text(title).hitTestable().evaluate().isNotEmpty;
      }, title);
      expect(saidGone, isFalse);
      expect(has(tester, 'unread'), isFalse);
      await tester.close();
    });
  }

  group('writing', () {
    testWidgets('a prompt is spoken, planned step by step, and run', (tester) async {
      final opened = await compose(tester, 'prompt');
      await tester.tapOn('speak');
      await tester.shows('Goals finish on time even when a wave runs long');
      await tester.tapOn('dictate-done');
      await tester.tapOn('send');
      await appears(tester, 'page-plan');
      await tester.shows('Splitting it into tasks');
      expect(find.text('Reading the order code'), findsOneWidget);
      await tester.shows('Shipping emails');
      await tester.shows('Plan ready');
      await reach(tester, 'wave-2');
      expect(find.text('Add the tracking link'), findsOneWidget);
      await tester.tapOn('run');
      await appears(tester, 'open-goal');
      expect(sent(opened, '/goals/9/run'), hasLength(1));
      await tester.tapOn('back');
      expect(has(tester, 'page-plan'), isFalse);
      await tester.close();
    });

    testWidgets('nothing is sent without words', (tester) async {
      final opened = await compose(tester, 'idea');
      await tester.tapOn('send');
      await appears(tester, 'trouble');
      expect(sent(opened, '/ideas'), isEmpty);
      await write(tester, 'A page for each room');
      expect(has(tester, 'trouble'), isFalse);
      await tester.close();
    });

    testWidgets('a draft is kept on Cancel, and there the next time', (tester) async {
      await compose(tester, 'task');
      await write(tester, 'Fix the footer');
      await write(tester, 'The links are old.', field: 1);
      await tester.tapOn('cancel');
      await tester.tapOn('keep-draft');
      await leaves(tester, 'page-new-task');
      await tester.tapOn('new');
      await tester.tapOn('new-task');
      await tester.shows('Fix the footer');
      expect(find.text('The links are old.'), findsOneWidget);
      await tester.tapOn('cancel');
      await tester.tapOn('delete-draft');
      await leaves(tester, 'page-new-task');
      await tester.tapOn('new');
      await tester.tapOn('new-task');
      await appears(tester, 'page-new-task');
      expect(find.text('Fix the footer'), findsNothing);
      await tester.close();
    });

    testWidgets('an empty form closes without a question', (tester) async {
      await compose(tester, 'backlog');
      await tester.tapOn('cancel');
      await leaves(tester, 'page-new-backlog');
      expect(has(tester, 'sheet-keep'), isFalse);
      await tester.close();
    });

    testWidgets('words go along when it becomes something else', (tester) async {
      final opened = await compose(tester, 'task');
      await write(tester, 'Undo on every list');
      await tester.tapOn('kind');
      await tester.tapOn('make-idea');
      await appears(tester, 'page-new-idea');
      expect(find.text('Undo on every list'), findsOneWidget);
      await tester.tapOn('send');
      await leaves(tester, 'page-new-idea');
      await tester.tapOn('undo-act');
      await appears(tester, 'page-idea');
      expect(sent(opened, '/ideas').single['title'], 'Undo on every list');
      await tester.close();
    });

    testWidgets('sideways, the fields keep clear of the notch, and the buttons stay by the thumb', (tester) async {
      await compose(tester, 'task', size: const Size(852, 393));
      tester.view.viewPadding = const FakeViewPadding(left: 59 * 3, right: 59 * 3, bottom: 21 * 3);
      await write(tester, 'Fix the footer');
      // A card holds them, with its own space inside.
      expect(tester.getTopLeft(find.byType(EditableText).first).dx, 59 + 16);
      expect(tester.getTopRight(find.byType(ButtonRow)).dx, 852 - 59);
      expect(tester.getSize(find.byType(ButtonRow)).width, 520);
      await tester.close();
    });

    testWidgets('with large letters, the microphone shares a row with Save, and its title is beside Cancel', (tester) async {
      await compose(tester, 'task', text: 2);
      final mic = tester.getRect(tester.id('dictate')), start = tester.getRect(tester.id('send'));
      expect(tester.getRect(tester.id('save')).center.dy, mic.center.dy);
      expect(mic.width, 56);
      expect(start.width, 393 - 32);
      expect(tester.getTopLeft(tester.id('kind')).dx - tester.getTopRight(tester.id('cancel')).dx, lessThan(16));
      await tester.close();
    });

    testWidgets('sideways with large letters, its button is after the words, or right above them', (tester) async {
      await compose(tester, 'task', size: const Size(852, 393), text: 2);
      final title = find.byType(EditableText).first, details = find.byType(EditableText).last;
      expect(tester.getTopLeft(title).dy, tester.getTopLeft(details).dy);
      await reach(tester, 'send');
      expect(tester.getTopLeft(tester.id('send')).dy, greaterThan(tester.getBottomLeft(title).dy));
      await tester.tap(title);
      tester.view.viewInsets = const FakeViewPadding(bottom: 200 * 3);
      await tester.rest();
      expect(tester.getBottomLeft(tester.id('send')).dy, lessThanOrEqualTo(tester.getTopLeft(title).dy));
      expect(tester.getTopLeft(tester.id('send')).dy, greaterThan(tester.getTopLeft(tester.id('project')).dy));
      await tester.close();
    });

    testWidgets('starts in the project of the list, and says where it went', (tester) async {
      final opened = await tester.open({'one'});
      await tester.until(() => opened.macs.all.first.isConnected, 'connecting');
      await tester.tapOn('tab-goals');
      await tester.tapOn('filter-project');
      await tester.tapOn('project-notes');
      await leaves(tester, 'page-projects');
      await tester.tapOn('new');
      await tester.tapOn('new-task');
      await appears(tester, 'page-new-task');
      expect(find.descendant(of: tester.id('project'), matching: find.text('notes')), findsOne);
      await write(tester, 'Fix the footer');
      await tester.tapOn('send');
      await leaves(tester, 'page-new-task');
      expect(sent(opened, '/tasks').single['project'], 'notes');
      expect(find.textContaining('notes'), findsWidgets);
      await tester.close();
    });

    testWidgets('its project changes in two taps, with the words, the cursor and the keyboard', (tester) async {
      final opened = await compose(tester, 'task', words: {'many'});
      await tester.until(() => opened.macs.all.every((mac) => mac.isConnected), 'connecting');
      await write(tester, 'Fix the footer');
      final words = tester.widget<EditableText>(find.byType(EditableText).first).controller;
      words.selection = const TextSelection.collapsed(offset: 3);
      await tester.rest();
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.tapOn('project');
      await appears(tester, 'page-projects');
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.enterText(find.byType(EditableText).last, 'design sy');
      await tester.rest();
      expect(tester.id('project-atlas-search'), findsNothing);
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await leaves(tester, 'page-projects');
      expect(find.descendant(of: tester.id('project'), matching: find.text('design-system')), findsOne);
      expect(words.text, 'Fix the footer');
      expect(words.selection, const TextSelection.collapsed(offset: 3));
      expect(tester.testTextInput.isVisible, isTrue);
      await tester.close();
    });

    testWidgets('Back leaves the project as it was', (tester) async {
      await compose(tester, 'task');
      await tester.tapOn('project');
      await appears(tester, 'page-projects');
      expect(has(tester, 'find-project'), isFalse, reason: 'two are seen at a glance');
      await tester.tapOn('back');
      await leaves(tester, 'page-projects');
      expect(has(tester, 'page-new-task'), isTrue);
      await tester.close();
    });

    testWidgets('a project without a checkout can’t be chosen for a prompt', (tester) async {
      await compose(tester, 'prompt', words: {'many'});
      await tester.tapOn('project');
      await appears(tester, 'project-field-notes');
      expect(find.text('No checkout on Studio'), findsOne);
      await tester.tapOn('project-field-notes');
      expect(has(tester, 'page-projects'), isTrue);
      await tester.close();
    });

    testWidgets('a draft of another project is under New, and opens in it', (tester) async {
      await compose(tester, 'task');
      await write(tester, 'Fix the footer');
      await tester.tapOn('project');
      await tester.tapOn('project-notes');
      await leaves(tester, 'page-projects');
      await tester.tapOn('cancel');
      await tester.tapOn('keep-draft');
      await leaves(tester, 'page-new-task');
      await tester.tapOn('tab-goals');
      await tester.tapOn('filter-project');
      await tester.tapOn('project-webapp');
      await leaves(tester, 'page-projects');
      await tester.tapOn('new');
      expect(find.descendant(of: tester.id('draft-0'), matching: find.text('notes')), findsOne);
      await tester.tapOn('draft-0');
      await appears(tester, 'page-new-task');
      expect(find.text('Fix the footer'), findsOne);
      expect(find.descendant(of: tester.id('project'), matching: find.text('notes')), findsOne);
      await tester.close();
    });

    testWidgets('a sent prompt is on Goals while it’s planned, and opens its plan', (tester) async {
      await compose(tester, 'prompt', words: {'one', 'unplanned'});
      await planned(tester, 'Email people when an order ships');
      await tester.tapOn('back');
      await leaves(tester, 'page-plan');
      await tester.tapOn('tab-goals');
      final row = find.byWidgetPredicate((one) => one is ItemRow && one.id.startsWith('plan-'));
      await tester.until(() => row.evaluate().isNotEmpty, 'the plan’s row');
      expect(find.descendant(of: row, matching: find.text('Email people when an order ships')), findsOne);
      await tester.tap(row);
      await appears(tester, 'page-plan');
      await tester.close();
    });

    testWidgets('a backlog item has a kind', (tester) async {
      final opened = await compose(tester, 'backlog');
      await write(tester, 'The cart forgets a code');
      await tester.tapOn('kind-gap');
      await tester.tapOn('send');
      await tester.until(() => sent(opened, '/backlog').isNotEmpty, 'sending');
      expect(sent(opened, '/backlog').single['kind'], 'gap');
      await tester.close();
    });

    testWidgets('a task that’s in the backlog already can start that instead', (tester) async {
      final opened = await compose(tester, 'task');
      mac(opened).refuses['/tasks/api/tasks'] = 'backlog_match';
      await write(tester, 'The cart forgets a discount code');
      await tester.tapOn('send');
      await appears(tester, 'sheet-match');
      mac(opened).refuses.clear();
      await tester.tapOn('start-new');
      await leaves(tester, 'page-new-task');
      expect(sent(opened, '/tasks').last['not_backlog'], isTrue);
      await tester.close();
    });

    testWidgets('a lost answer keeps the form, and tries the same again', (tester) async {
      final opened = await compose(tester, 'idea');
      await write(tester, 'A page for each room');
      mac(opened).losesAnswers = true;
      await tester.tapOn('send');
      await appears(tester, 'not-sent');
      mac(opened).losesAnswers = false;
      await tester.until(() => opened.macs.all.first.isConnected, 'connecting again');
      await tester.tapOn('again');
      await leaves(tester, 'page-new-idea');
      expect({for (final one in sent(opened, '/ideas')) one['request_id']}, hasLength(1));
      await tester.close();
    });

    testWidgets('says so when the phone may not listen', (tester) async {
      await compose(tester, 'prompt', words: {'one', 'mute'});
      await tester.tapOn('speak');
      await appears(tester, 'open-settings');
      await tester.close();
    });
  });

  group('a plan', () {
    testWidgets('that’s stopped gives the words back', (tester) async {
      final opened = await compose(tester, 'prompt');
      await planned(tester, 'Email people when an order ships.');
      await tester.tapOn('stop-planning');
      await appears(tester, 'page-new-prompt');
      expect(find.text('Email people when an order ships.'), findsOneWidget);
      expect(sent(opened, '/phone/goal-plans/7/drop'), hasLength(1));
      await tester.close();
    });

    testWidgets('that failed is planned again', (tester) async {
      await compose(tester, 'prompt', words: {'one', 'unplanned'});
      await planned(tester, 'Email people when an order ships.');
      await appears(tester, 'why-stopped');
      await tester.tapOn('plan-again');
      await tester.shows('Planning');
      await tester.shows('Plan ready');
      await tester.close();
    });

    testWidgets('that failed is planned again with other words', (tester) async {
      final opened = await compose(tester, 'prompt', words: {'one', 'unplanned'});
      await planned(tester, 'Email people.');
      await appears(tester, 'why-stopped');
      await tester.tapOn('change-words');
      await appears(tester, 'page-new-prompt');
      await write(tester, 'Email people when an order ships.');
      await tester.tapOn('send');
      await leaves(tester, 'page-new-prompt');
      expect(sent(opened, '/phone/goal-plans/7/retry').single['words'], 'Email people when an order ships.');
      await tester.shows('Plan ready');
      await tester.close();
    });

    testWidgets('that can’t run says what’s in the way, and starts over', (tester) async {
      await compose(tester, 'prompt', words: {'one', 'problem'});
      await planned(tester, 'Email people when an order ships.');
      await appears(tester, 'problems');
      expect(has(tester, 'run'), isFalse);
      await tester.tapOn('change-words');
      await appears(tester, 'page-new-prompt');
      expect(find.text('Email people when an order ships.'), findsOneWidget);
      await tester.close();
    });

    testWidgets('that can’t run is planned again on the same page', (tester) async {
      final opened = await compose(tester, 'prompt', words: {'one', 'problem'});
      await planned(tester, 'Email people when an order ships.');
      await appears(tester, 'problems');
      expect(has(tester, 'open-goal'), isFalse);
      await tester.tapOn('plan-again');
      await tester.shows('Planning');
      await tester.shows('Plan ready');
      expect(has(tester, 'problems'), isFalse);
      expect(sent(opened, '/phone/goals/9/replan'), hasLength(1));
      await tester.tapOn('more');
      await tester.tapOn('drop-goal');
      await leaves(tester, 'page-plan');
      await tester.tapOn('undo-act');
      await tester.shows('Plan ready');
      await tester.close();
    });

    testWidgets('is dropped, and Undo brings it back', (tester) async {
      final opened = await compose(tester, 'prompt');
      await planned(tester, 'Email people when an order ships.');
      await tester.shows('Plan ready');
      await tester.tapOn('more');
      await tester.tapOn('drop-goal');
      await leaves(tester, 'page-plan');
      await tester.tapOn('undo-act');
      await appears(tester, 'page-plan');
      await tester.shows('Plan ready');
      expect(sent(opened, '/phone/goals/9/restore'), hasLength(1));
      await tester.close();
    });
  });

  group('a planned task', () {
    const words = 'Email people when an order ships.', title = 'Email a tracking link when an order ships';

    Future<Opened> task(WidgetTester tester) async {
      final opened = await compose(tester, 'prompt');
      await tester.tapOn('as-task');
      await planned(tester, words);
      await tester.shows('Task ready');
      return opened;
    }

    testWidgets('says what Claude made of the prompt, and starts', (tester) async {
      final opened = await task(tester);
      expect(sent(opened, '/phone/goal-plans').single, containsPair('as', 'task'));
      expect(find.text(title), findsWidgets);
      await reach(tester, 'your-words');
      for (final text in ['Send it from the job that marks an order shipped.', 'About 40 minutes', words]) {
        expect(find.text(text), findsOneWidget);
      }
      await tester.tapOn('start');
      await tester.shows('Running');
      expect(sent(opened, '/tasks/46/start'), hasLength(1));
      expect(has(tester, 'more'), isFalse);
      await tester.tapOn('open-task');
      await appears(tester, 'page-task');
      await tester.close();
    });

    testWidgets('is changed in place, and saved', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('edit');
      await appears(tester, 'page-edit-task');
      expect(has(tester, 'kind'), isFalse);
      await write(tester, 'Email a link');
      await write(tester, 'From the shipping job.\n\nDone when: One email goes out.', field: 1);
      await tester.tapOn('save');
      await leaves(tester, 'page-edit-task');
      await tester.shows('Email a link');
      expect(find.text('One email goes out.'), findsOneWidget);
      final edit = sent(opened, '/phone/tasks/46/edit').single;
      expect(
        [edit['title'], edit['detail'], edit['done_when']],
        ['Email a link', 'From the shipping job.', 'One email goes out.'],
      );
      expect(sent(opened, '/tasks/46/start'), isEmpty);
      await tester.close();
    });

    testWidgets('is saved and started at once', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('edit');
      await write(tester, 'Email a link');
      await tester.tapOn('send');
      await leaves(tester, 'page-edit-task');
      await tester.shows('Running');
      expect(sent(opened, '/phone/tasks/46/edit'), hasLength(1));
      expect(sent(opened, '/tasks/46/start'), hasLength(1));
      await tester.close();
    });

    testWidgets('asks before changes to it are lost', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('edit');
      await appears(tester, 'page-edit-task');
      await tester.tapOn('cancel');
      await leaves(tester, 'page-edit-task');
      await tester.tapOn('edit');
      await write(tester, 'Email a link');
      await tester.tapOn('cancel');
      await tester.tapOn('undo-edits');
      await leaves(tester, 'page-edit-task');
      expect(find.text(title), findsWidgets);
      expect(sent(opened, '/phone/tasks/46/edit'), isEmpty);
      await tester.close();
    });

    testWidgets('is planned as a goal too, and Undo goes back', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('more');
      await tester.tapOn('plan-other');
      await tester.shows('Planning it as a goal');
      await appears(tester, 'stop-planning');
      await tester.tapOn('undo-act');
      await tester.shows('Task ready');
      expect(sent(opened, '/phone/goal-plans/7/plan-as').single, containsPair('as', 'goal'));
      expect(sent(opened, '/phone/goal-plans/8/drop'), hasLength(1));
      expect(has(tester, 'undo'), isFalse);
      await tester.close();
    });

    testWidgets('goes back to its page when the other plan is stopped', (tester) async {
      await task(tester);
      await tester.tapOn('more');
      await tester.tapOn('plan-other');
      await tester.tapOn('stop-planning');
      await tester.shows('Task ready');
      expect(has(tester, 'page-new-prompt'), isFalse);
      await tester.close();
    });

    testWidgets('and its goal are a tap apart, until one runs', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('more');
      await tester.tapOn('plan-other');
      await tester.shows('Shipping emails');
      await tester.shows('Plan ready');
      expect(has(tester, 'undo'), isFalse);
      await tester.tapOn('more');
      expect(find.text('Go back to the one-task plan'), findsOneWidget);
      await tester.tapOn('plan-other');
      await tester.shows('Task ready');
      await tester.tapOn('more');
      await tester.tapOn('plan-other');
      await tester.shows('Plan ready');
      expect(sent(opened, '/phone/goal-plans/7/plan-as'), hasLength(1));
      await tester.tapOn('run');
      await appears(tester, 'open-goal');
      expect(has(tester, 'more'), isFalse);
      await tester.close();
    });

    testWidgets('is dropped, and its words can be planned again', (tester) async {
      final opened = await task(tester);
      await tester.tapOn('more');
      await tester.tapOn('drop-task');
      await leaves(tester, 'page-plan');
      expect(sent(opened, '/phone/tasks/46/drop'), hasLength(1));
      await tester.tapOn('undo-act');
      await appears(tester, 'page-new-prompt');
      expect(find.text(words), findsOneWidget);
      await tester.close();
    });

    testWidgets('is under New on Goals, with its state', (tester) async {
      await task(tester);
      await tester.tapOn('back');
      await leaves(tester, 'page-plan');
      await tester.tapOn('tab-goals');
      final row = find.byWidgetPredicate((one) => one is ItemRow && one.id == 'plan-7');
      await tester.until(() => row.evaluate().isNotEmpty, 'the task’s row');
      for (final text in [title, 'Task ready']) {
        expect(find.descendant(of: row, matching: find.text(text)), findsOne);
      }
      await tester.tap(row);
      await appears(tester, 'page-plan');
      await tester.close();
    });

    testWidgets('keeps the end of a long text when it’s changed', (tester) async {
      final opened = await task(tester);
      const start = 'Send it from the job', end = ' that marks an order shipped 📦.';
      final studio = mac(opened);
      studio
        ..change('/phone/tasks/46', (task) => task..addAll({'detail': start, 'cut': ['detail']}))
        ..answers['${Call.base}/phone/text?of=T46&field=detail&from=${start.length}'] = {
          'text': end,
          'next': null,
          'length': 50,
        }
        ..say('task', {'task': studio.answers['${Call.base}/phone/tasks/46']});
      await tester.shows('$start$end');
      await tester.tapOn('edit');
      await write(tester, 'Email a link');
      await tester.tapOn('save');
      await leaves(tester, 'page-edit-task');
      expect(sent(opened, '/phone/tasks/46/edit').single, containsPair('detail', '$start$end'));
      await tester.close();
    });

    testWidgets('has what was sent with its prompt', (tester) async {
      final opened = await task(tester);
      final studio = mac(opened)
        ..change('/phone/tasks/46', (task) => task['attachments'] = 1)
        ..answers['${Call.base}/phone/attachments?of=T46'] = {
          'items': [
            {
              'id': 21,
              'kind': 'other',
              'title': 'Mockup.jpg',
              'at': '2026-09-21T14:10:00Z',
              'ref': null,
              'url': null,
              'file': '/tasks/files/21',
            },
          ],
          'total': 1,
          'next': null,
        };
      studio.say('task', {'task': studio.answers['${Call.base}/phone/tasks/46']});
      await tester.until(() => find.text('Mockup.jpg').evaluate().isNotEmpty, 'the picture');
      await tester.close();
    });

    testWidgets('comes from a new task that Claude plans first', (tester) async {
      final opened = await compose(tester, 'task');
      await write(tester, 'Email people');
      await write(tester, 'When an order ships.', field: 1);
      await reach(tester, 'plans-first');
      await tester.tapOn('plans-first');
      expect(has(tester, 'save'), isFalse);
      await tester.tapOn('send');
      await tester.shows('Task ready');
      final asked = sent(opened, '/phone/goal-plans').single;
      expect([asked['as'], asked['run'], asked['words']], ['task', false, 'Email people\n\nWhen an order ships.']);
      await tester.close();
    });

    testWidgets('isn’t offered by a Mac that can’t plan one', (tester) async {
      final opened = await tester.open({'one'}), first = opened.macs.all.first;
      await tester.until(() => first.isConnected, 'connecting');
      mac(opened)
        ..change('/phone/mac', (mac) => mac['features'] = <String>[])
        ..drop();
      await tester.until(() => first.mac!.features.isEmpty);
      await tester.tapOn('new');
      await tester.tapOn('new-prompt');
      await appears(tester, 'page-new-prompt');
      expect(has(tester, 'as-task'), isFalse);
      await planned(tester, words);
      await tester.shows('Plan ready');
      expect(sent(opened, '/phone/goal-plans').single.containsKey('as'), isFalse);
      await tester.tapOn('more');
      expect(has(tester, 'plan-other'), isFalse);
      await tester.close();
    });
  });

  group('ideas', () {
    testWidgets('are grouped by what they wait for', (tester) async {
      await tester.open({'one'});
      await tester.tapOn('tab-ideas');
      await tester.shows('Ready to decide');
      await tester.shows('With Claude');
      expect(find.textContaining('Researching, 7 min'), findsOneWidget);
      await tester.shows('Not looked into');
      expect(tester.getTopLeft(tester.id('idea-I41').first).dy, lessThan(tester.getTopLeft(tester.id('idea-I38').first).dy));
      await reach(tester, 'shelved');
      expect(has(tester, 'idea-I25'), isFalse);
      await tester.tapOn('shelved');
      await appears(tester, 'idea-I25');
      await tester.close();
    });

    testWidgets('questions are answered one after another, then it’s planned', (tester) async {
      final opened = await openIdea(tester, 'I41');
      await reach(tester, 'choice-1');
      await tester.tapOn('send-answer');
      expect(find.text('Choose or write an answer first'), findsOneWidget);
      await tester.tapOn('choice-1');
      await tester.enterText(find.byType(EditableText), 'Not on Sundays');
      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.rest();
      await tester.tapOn('send-answer');
      await tester.shows('Where does it go when Today is already full?');
      expect(sent(opened, '/ideas/I41/answer').single['answer'], 'Finished tasks. Not on Sundays');
      await tester.enterText(find.byType(EditableText), 'In the header');
      await tester.rest();
      await tester.tapOn('plan');
      await tester.until(() => sent(opened, '/ideas/I41/plan').isNotEmpty, 'planning');
      expect(sent(opened, '/ideas/I41/answer').last['answer'], 'In the header');
      await appears(tester, 'open-plan');
      await tester.tapOn('open-plan');
      await appears(tester, 'page-plan');
      await tester.close();
    });

    testWidgets('a half-written answer is there the next time', (tester) async {
      await openIdea(tester, 'I41');
      await reach(tester, 'choice-2');
      await tester.tapOn('choice-2');
      await tester.enterText(find.byType(EditableText), 'Not on Sundays');
      await tester.rest();
      await tester.tapOn('back');
      await leaves(tester, 'page-idea');
      await tester.tapOn('idea-I41');
      await appears(tester, 'page-idea');
      expect(find.text('Not on Sundays'), findsOneWidget);
      await tester.close();
    });

    testWidgets('one nobody looked into is researched', (tester) async {
      await openIdea(tester, 'I44');
      await tester.tapOn('research');
      await tester.until(() => has(tester, 'verdict'), 'the report');
      await tester.close();
    });

    testWidgets('research is stopped, and its words are kept', (tester) async {
      final opened = await openIdea(tester, 'I44');
      await tester.tapOn('research');
      await tester.until(() => has(tester, 'stop-research'), 'the research');
      expect(find.textContaining('Researching, 1 min'), findsOneWidget);
      await tester.tapOn('stop-research');
      await tester.until(() => has(tester, 'research'), 'the idea as it was');
      expect(sent(opened, '/ideas/I44/stop'), hasLength(1));
      expect(has(tester, 'stop-research'), isFalse);
      expect(has(tester, 'verdict'), isFalse);
      await tester.tapOn('back');
      await leaves(tester, 'page-idea');
      await tester.shows('Not looked into');
      await tester.close();
    });

    testWidgets('research can’t be stopped on a Mac that doesn’t say it can', (tester) async {
      final opened = await openIdea(tester, 'I43');
      expect(has(tester, 'stop-research'), isTrue);
      mac(opened)
        ..change('/phone/mac', (mac) => mac['features'] = <String>[])
        ..drop();
      await tester.until(() => !has(tester, 'stop-research'), 'the button leaving');
      await tester.close();
    });

    testWidgets('one is dropped once that’s sure', (tester) async {
      final opened = await openIdea(tester, 'I38');
      await tester.tapOn('more');
      await tester.tapOn('drop-idea');
      await tester.tapOn('keep-it');
      expect(sent(opened, '/ideas/I38/drop'), isEmpty);
      await tester.tapOn('more');
      await tester.tapOn('drop-idea');
      await tester.tapOn('drop-it');
      await leaves(tester, 'page-idea');
      await leaves(tester, 'idea-I38');
      await tester.close();
    });

    testWidgets('one that’s deleted on the Mac says so', (tester) async {
      final opened = await openIdea(tester, 'I38');
      mac(opened)
        ..refuses['/tasks/api/phone/ideas/I38'] = 'not_found'
        ..say('idea_gone', {'ref': 'I38'});
      await tester.shows('This idea was deleted');
      await tester.close();
    });
  });

  for (final (size, text) in const [(Size(320, 568), 2.0), (Size(320, 568), 3.1), (Size(852, 393), 1.0), (Size(852, 393), 2.0)]) {
    for (final thing in ['prompt', 'task', 'backlog']) {
      testWidgets('a new $thing fits in $size at $text', (tester) async {
        await compose(tester, thing, size: size, text: text);
        await write(tester, 'Goals finish on time even when a wave runs long, on every Mac in the house');
        expect(tester.takeException(), isNull);
        if (thing == 'prompt') {
          if (!has(tester, 'send')) await reach(tester, 'send');
          await tester.tapOn('send');
          await tester.shows('Plan ready');
          expect(tester.takeException(), isNull);
        }
        await tester.close();
      });
    }

    testWidgets('an idea fits in $size at $text', (tester) async {
      await openIdea(tester, 'I41', size: size, text: text);
      await reach(tester, 'code');
      expect(tester.takeException(), isNull);
      await tester.close();
    });
  }
}
