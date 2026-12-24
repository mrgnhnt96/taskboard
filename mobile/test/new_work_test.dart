import 'dart:convert';

import 'package:flutter/widgets.dart' show TextRange;
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/call.dart';
import 'package:taskboard_phone/compose/composer.dart';
import 'package:taskboard_phone/compose/drafts.dart';
import 'package:taskboard_phone/compose/listener.dart';
import 'package:taskboard_phone/frame/frame.dart';
import 'package:taskboard_phone/frame/new_menu.dart';
import 'package:taskboard_phone/frame/together.dart';
import 'package:taskboard_phone/ideas/reading.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/later.dart';
import 'package:taskboard_phone/models/work.dart';
import 'package:taskboard_phone/plan/reading.dart';
import 'package:taskboard_phone/screens/ideas_tab.dart';
import 'package:taskboard_phone/stand_in/alerts.dart';
import 'package:taskboard_phone/stand_in/listener.dart';
import 'package:taskboard_phone/stand_in/new_work.dart';
import 'package:taskboard_phone/store/files.dart';
import 'package:taskboard_phone/theme/palette.dart';

import 'support.dart';

/// The form for something new, over one stand-in Mac.
class _Form {
  late final setup = Setup(listener: listener);
  final listener = StandInListener(says: null);
  late final frame = Frame(setup.macs, phoneName: 'Alex’s iPhone', model: 'iPhone', alerts: StandInAlerts());
  late final Composer composer;
  final sent = <Sent>[];
  var closed = 0;

  Drafts get drafts => frame.drafts;

  /// What's kept of a kind, in the project of the form.
  Writing? kept(NewThing thing) => drafts.find(thing, webapp)?.writing;
  Spot get webapp => (mac: setup.store.id, project: 'webapp');
  Spot get notes => (mac: setup.store.id, project: 'notes');
  void keep(NewThing thing, Writing writing) =>
      drafts.keep(drafts.at(thing, writing.spot ?? webapp), writing.at(writing.spot ?? webapp));

  Future<void> open(NewThing thing) async {
    await setup.connect();
    composer = Composer(frame.drafts.at(thing, frame.here), frame, close: () => closed++, open: sent.add)..projects.follow(setup.macs.all);
    addTearDown(composer.dispose);
    await eventually(() => composer.home != null, 'reading the projects');
  }

  List<Json> asked(String path) => [for (final one in setup.mac.askedFor('POST', path)) one.fields];
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  Future<_Form> opened(NewThing thing) async {
    final it = _Form();
    await it.open(thing);
    return it;
  }

  group('drafts', () {
    const webapp = (mac: 'm', project: 'webapp'), notes = (mac: 'm', project: 'notes');
    void keep(Drafts drafts, NewThing thing, Spot spot, String words) {
      final draft = drafts.at(thing, spot);
      drafts.keep(draft, draft.writing.copyWith(words: words));
    }

    test('are there the next time the app opens, one of each kind in each project', () {
      final folder = temporaryFolder();
      final drafts = Drafts(Files(folder));
      keep(drafts, NewThing.prompt, webapp, 'Ship it');
      keep(drafts, NewThing.prompt, notes, 'Tag them');
      keep(drafts, NewThing.task, webapp, 'Fix the footer');
      drafts
        ..use(webapp)
        ..use(notes)
        ..setAnswer('m', 'I4', 9, 'who', 'The buyer');
      final again = Drafts(Files(folder));
      expect(again.find(NewThing.prompt, webapp)!.writing.words, 'Ship it');
      expect(again.find(NewThing.prompt, notes)!.writing.words, 'Tag them');
      expect(again.find(NewThing.task, notes), isNull);
      expect([for (final one in again.all) one.writing.words], ['Fix the footer', 'Tag them', 'Ship it']);
      expect(again.used, [notes, webapp]);
      expect(again.answer('m', 'I4', 9, 'who'), 'The buyer');
      expect(again.answer('m', 'I4', 10, 'who'), isEmpty, reason: 'a new report asks anew');
      again.dropAnswers('m', 'I4');
      expect(Drafts(Files(folder)).hasAnswer('m', 'I4'), isFalse);
    });

    test('without words aren’t kept', () {
      final folder = temporaryFolder(), drafts = Drafts(Files(folder));
      keep(drafts, NewThing.task, webapp, 'Fix the footer');
      keep(drafts, NewThing.task, webapp, ' ');
      expect(Drafts(Files(folder)).all, isEmpty);
    });

    test('a backlog item starts with the kind of the last one', () {
      final folder = temporaryFolder(), drafts = Drafts(Files(folder)), draft = drafts.at(NewThing.backlog, webapp);
      drafts
        ..keep(draft, draft.writing.copyWith(words: 'No undo', kind: IssueKind.gap))
        ..drop(draft);
      expect(Drafts(Files(folder)).at(NewThing.backlog, notes).writing.kind, IssueKind.gap);
    });

    test('of the old version are read once, into the new file', () {
      final folder = temporaryFolder(), files = Files(folder);
      void old(String name, Writing writing) => files.write(name, utf8.encode(jsonEncode(writing.json)));
      old('goal.json', const Writing(words: 'Ship it', runs: true, mac: 'm', project: 'webapp'));
      old('issue.json', const Writing(kind: IssueKind.gap, mac: 'm', project: 'notes'));
      old('task.json', const Writing(words: 'Fix the footer'));
      final drafts = Drafts(files);
      expect(
        drafts.find(NewThing.prompt, webapp)!.writing,
        const Writing(words: 'Ship it', runs: true, mac: 'm', project: 'webapp'),
      );
      expect(drafts.all, hasLength(2));
      expect(drafts.used, containsAll([webapp, notes]));
      expect([for (final name in ['goal.json', 'issue.json', 'task.json']) files.has(name)], everyElement(isFalse));
      final again = Drafts(Files(folder));
      expect(again.all, hasLength(2));
      expect(again.at(NewThing.backlog, notes).writing.kind, IssueKind.gap);
      expect(again.at(NewThing.task, notes).writing.words, 'Fix the footer', reason: 'it had no project yet');
    });

    test('that can’t be read count as none', () {
      final folder = temporaryFolder();
      Files(folder)
        ..write('task.json', 'not json'.codeUnits)
        ..write('new.json', 'not json'.codeUnits);
      expect(Drafts(Files(folder)).all, isEmpty);
    });

    test('change shape with the kind', () {
      const task = Writing(words: 'Fix the footer', detail: 'The links are old.');
      final prompt = task.carried(NewThing.task, NewThing.prompt);
      expect(prompt.words, 'Fix the footer\n\nThe links are old.');
      expect(prompt.detail, isEmpty);
      expect(prompt.plan, PlanKind.task);
      expect(prompt.carried(NewThing.prompt, NewThing.idea), task);
      expect(task.carried(NewThing.task, NewThing.backlog), task);
    });
  });

  group('the form', () {
    test('asks before it puts words over a draft', () async {
      final it = await opened(NewThing.task);
      it.keep(NewThing.idea, const Writing(words: 'A strip', detail: 'Of days.'));
      it.composer
        ..type('Undo everywhere', Field.words)
        ..change(NewThing.idea);
      expect(it.composer.thing, NewThing.task);
      final words = (it.composer.asking! as AskClash).words;
      it.composer.settle(words, adding: true);
      expect(it.composer.thing, NewThing.idea);
      expect(it.composer.writing.words, 'A strip');
      expect(it.composer.writing.detail, 'Of days.\n\nUndo everywhere');
      expect(it.kept(NewThing.task), isNull);
    });

    test('asks on Cancel only when something is written', () async {
      final it = await opened(NewThing.prompt);
      it.composer
        ..type('Ship it', Field.words)
        ..leave();
      expect(it.closed, 0);
      expect(it.composer.asking, isA<AskKeep>());
      it.composer.deleteDraft();
      expect(it.closed, 1);
      expect(it.kept(NewThing.prompt), isNull);
      final other = await opened(NewThing.prompt);
      other.composer.leave();
      expect(other.closed, 1);
    });

    test('a goal goes where agents can run, and the draft goes once it’s sent', () async {
      final it = await opened(NewThing.prompt);
      expect(it.composer.home!.spot, it.webapp);
      it.composer
        ..type('Email people when an order ships.', Field.words)
        ..setRuns(true);
      expect(it.composer.needsFace, isTrue);
      await it.composer.send();
      expect(it.sent.single, isA<SentPrompt>());
      expect(it.asked('/phone/goal-plans').single, containsPair('run', true));
      expect(it.kept(NewThing.prompt), isNull);
    });

    test('starts in the project of the list, else in the one used last', () async {
      final it = await opened(NewThing.task);
      expect(it.frame.here, isNull);
      it.drafts.use(it.notes);
      expect(it.frame.here, it.notes);
      it.frame.keepTo(FrameTab.goals, it.webapp);
      expect(it.frame.here, it.webapp);
      it.frame.keepTo(FrameTab.goals, (mac: 'another', project: 'webapp'));
      expect(it.frame.here, it.notes, reason: 'its Mac isn’t shown');
    });

    test('a goal’s project without a checkout stays, with the reason', () async {
      final it = await opened(NewThing.prompt);
      final notes = it.composer.homes.firstWhere((one) => one.project == 'notes');
      it.composer
        ..type('Tag them', Field.words)
        ..choose(notes);
      expect(it.composer.home!.spot, it.notes);
      expect(it.composer.whyNot(notes), 'No checkout on Studio');
      expect(it.composer.isOff, isTrue);
      it.composer.change(NewThing.idea);
      expect(it.composer.home!.spot, it.notes);
      expect(it.composer.isOff, isFalse);
    });

    test('another project takes the words along', () async {
      final it = await opened(NewThing.task);
      it.composer
        ..type('Fix the footer', Field.words)
        ..moved(const TextRange.collapsed(3), Field.words)
        ..choose(it.composer.homes.firstWhere((one) => one.project == 'notes'));
      expect(it.composer.writing.words, 'Fix the footer');
      expect(it.composer.cursor, const TextRange.collapsed(3));
      expect(it.kept(NewThing.task), isNull);
      expect(it.drafts.find(NewThing.task, it.notes)!.writing.words, 'Fix the footer');
      await it.composer.send();
      expect(it.asked('/tasks').single['project'], 'notes');
      expect(it.frame.here, it.notes);
    });

    test('a refused send keeps the words', () async {
      final it = await opened(NewThing.idea);
      it.setup.mac.refuses['${Call.base}/ideas'] = 'bad_request';
      it.composer.type('A strip', Field.words);
      await it.composer.send();
      expect(it.composer.failure!.words, startsWith('Not saved.'));
      expect(it.composer.writing.words, 'A strip');
      expect(it.sent, isEmpty);
      expect(it.closed, 0);
    });

    test('a plan that can’t be tried again is sent as a new one', () async {
      final it = await opened(NewThing.prompt);
      it.composer.bring(const Bringing(NewThing.prompt, Writing(words: 'Ship it', retries: 6)));
      it.setup.mac.refuses['${Call.base}/phone/goal-plans/6/retry'] = 'not_found';
      await it.composer.send();
      expect(it.composer.writing.retries, isNull);
      it.setup.mac.refuses.clear();
      await it.composer.send();
      expect(it.asked('/phone/goal-plans'), hasLength(1));
    });
  });

  group('dictation', () {
    test('goes in where the cursor is', () async {
      final it = await opened(NewThing.task);
      it.composer
        ..type('Fix the footer', Field.words)
        ..moved(const TextRange.collapsed(3), Field.words);
      await it.composer.listen();
      it.listener
        ..say(const HeardWords('all'))
        ..say(const HeardWords('all of'));
      expect(it.composer.writing.words, 'Fix all of the footer');
      it.listener
        ..say(const HeardAll())
        ..say(const HeardWords('it in'));
      expect(it.composer.writing.words, 'Fix all of it in the footer');
      it.composer.stopListening();
      expect(it.listener.isListening, isFalse);
      expect(it.composer.cursor, const TextRange.collapsed(16));
      await it.composer.listen();
      it.listener.say(const HeardWords('today'));
      expect(it.composer.writing.words, 'Fix all of it in today the footer', reason: 'it goes on after what was said');
    });

    test('goes on after what’s typed meanwhile, and in the other field', () async {
      final it = await opened(NewThing.task);
      await it.composer.listen();
      it.listener.say(const HeardWords('Fix the header'));
      it.composer.type('Fix the header,', Field.words);
      it.listener.say(const HeardWords('now'));
      expect(it.composer.writing.words, 'Fix the header, now');
      it.composer.moved(null, Field.detail);
      it.listener.say(const HeardWords('The links are old.'));
      expect(it.composer.writing.detail, 'The links are old.');
    });

    test('says why it can’t', () async {
      final it = await opened(NewThing.prompt);
      it.listener.trouble = ListenTrouble.denied;
      await it.composer.listen();
      expect(it.composer.isListening, isFalse);
      expect(it.composer.listenTrouble, ListenTrouble.denied);
    });
  });

  group('a plan reads', () {
    late Setup setup;
    setUp(() async {
      setup = Setup();
      NewWork(setup.mac, pace: const Duration(milliseconds: 1));
      await setup.connect();
    });

    Goal goal(Json changes) => Goal({
      ...fixtures.reads.firstWhere((read) => read.route == '/phone/goals/:id').answer!,
      'state': 'ready',
      'paused': false,
      'failed': 0,
      'needs': 0,
      'active': 0,
      'done': 0,
      'start_at': null,
      'plan_check': {'state': 'done', 'problems': <Object?>[]},
      'can': ['run', 'run_at', 'drop'],
      ...changes,
    });
    PlanReading read(Json changes) => PlanReading(null, goal(changes), setup.store);

    test('ready, and can be run or turned down', () {
      final it = read({});
      expect(it.stage, PlanStage.ready);
      expect(it.buttons.map((one) => one.id), contains('run'));
      expect(it.canDrop, isTrue);
    });

    test('blocked while its check finds a problem', () {
      final it = read({
        'plan_check': {'state': 'done', 'problems': ['Two tasks change one file.']},
        'can': ['drop', 'replan'],
      });
      expect(it.stage, PlanStage.blocked);
      expect(it.buttons.map((one) => (one.id, one.isMain)), [('change-words', false), ('plan-again', true)]);
    });

    test('blocked on a Mac that can’t plan it again', () {
      final it = read({
        'plan_check': {'state': 'done', 'problems': ['Two tasks change one file.']},
        'can': ['drop'],
      });
      expect(it.buttons.map((one) => one.id), ['change-words']);
    });

    test('past its plan once something needs the owner', () {
      expect(read({'state': 'running', 'needs': 1}).stage, PlanStage.past);
      expect(read({'state': 'finished'}).state, 'Done');
      expect(read({'state': 'running', 'active': 1}).stage, PlanStage.running);
    });

    PlanReading readTask(Json changes) {
      final read = fixtures.reads.firstWhere((read) => read.target.endsWith('/tasks/32'));
      return PlanReading(null, null, setup.store, task: Task({...read.answer!, ...changes}));
    }

    test('one task that’s ready is edited, started or dropped', () {
      final it = readTask({});
      expect((it.stage, it.state, it.tone), (PlanStage.ready, 'Task ready', Tone.needs));
      expect(it.buttons.map((one) => (one.id, one.isMain, one.needsFace)), [('edit', false, false), ('start', true, true)]);
      expect(it.canDrop, isTrue);
    });

    test('one task has only the buttons its Mac allows', () {
      final it = readTask({'can': ['start']});
      expect(it.buttons.map((one) => one.id), ['start']);
      expect(it.canDrop, isFalse);
    });

    test('one task that runs, waits or is done', () {
      final running = readTask({'status': 'working', 'group': 'working', 'can': ['stop']});
      expect((running.stage, running.state, running.tone), (PlanStage.running, 'Running', Tone.working));
      expect(readTask({'status': 'done', 'group': 'done', 'can': <String>[]}).stage, PlanStage.past);
      expect(readTask({'status': 'queued', 'group': 'waiting', 'can': <String>[]}).buttons, isEmpty);
    });

    test('one task on Goals reads like its page', () {
      final read = fixtures.reads.firstWhere((read) => read.target.endsWith('/goal-plans/9'));
      expect(PlanReading(GoalPlan(read.answer!), null, setup.store).state, 'Task ready');
    });
  });

  test('an idea being researched says for how long', () {
    final now = DateTime.utc(2026, 9, 21, 14);
    String? said(Duration? ago) => IdeaRow({
      'ref': 'I4',
      'title': 'Split a card',
      'project': 'webapp',
      'state': 'digging',
      'planning': false,
      'questions': 0,
      'goal': null,
      'updated_at': '2026-09-21T13:00:00Z',
      if (ago != null) 'researching_since': now.subtract(ago).toIso8601String(),
    }).look(now: now).$1;
    expect(said(const Duration(minutes: 6, seconds: 40)), 'Researching, 6 min');
    expect(said(Duration.zero), 'Researching, 1 min');
    // The Mac's clock can be ahead of the phone's.
    expect(said(const Duration(minutes: -3)), 'Researching, 1 min');
    // An older Mac doesn't say.
    expect(said(null), 'Researching');
  });

  test('ideas are put by what they wait for', () async {
    final setup = Setup();
    await setup.connect();
    Placed<IdeaRow> idea(int number, {int questions = 0, bool planning = false, String? goal}) => Placed(
      setup.store,
      IdeaRow({
        'ref': 'I$number',
        'title': 'Idea $number',
        'project': 'webapp',
        'state': 'reported',
        'planning': planning,
        'questions': questions,
        'goal': goal,
        'updated_at': '2026-09-21T14:0$number:00Z',
      }),
    );
    List<String> refs(List<Placed<IdeaRow>> ideas) => [for (final one in ideas) one.item.ref];
    final groups = IdeaGroups(
      reported: [idea(1), idea(2, questions: 2), idea(3, planning: true)],
      researching: [idea(4)],
      fresh: [idea(5), idea(6, planning: true)],
      planned: [idea(7, goal: 'G7'), idea(8, goal: 'G8')],
      readyGoals: {'${setup.store.id} G7'},
    );
    expect(refs(groups.toDecide), ['I2', 'I7', 'I1']);
    expect(refs(groups.withClaude), ['I6', 'I4', 'I3']);
    expect(refs(groups.fresh), ['I5']);
    expect(refs(groups.planned), ['I8']);
  });
}
