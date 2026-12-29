import 'dart:async';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/act.dart';
import 'package:taskboard_phone/api/call.dart';
import 'package:taskboard_phone/compose/attached.dart';
import 'package:taskboard_phone/compose/drafts.dart' show Drafts;
import 'package:taskboard_phone/compose/picker.dart';
import 'package:taskboard_phone/frame/lost.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/needs.dart';
import 'package:taskboard_phone/models/shared.dart';
import 'package:taskboard_phone/needs/back.dart';
import 'package:taskboard_phone/needs/doing.dart';
import 'package:taskboard_phone/needs/draft.dart';
import 'package:taskboard_phone/needs/held.dart';
import 'package:taskboard_phone/needs/look.dart';
import 'package:taskboard_phone/needs/matter.dart';
import 'package:taskboard_phone/needs/needs_desk.dart';
import 'package:taskboard_phone/needs/outcome.dart';
import 'package:taskboard_phone/stand_in/picker.dart';
import 'package:taskboard_phone/store/files.dart';
import 'package:taskboard_phone/store/settings.dart';

import 'support.dart';

const _question = 'k_Vb81nXw2RkCq', _picker = 'k_c4TzY7uPq1Hs', _design = 'k_Lw0eRr5Jm8Na', _todo = 'k_Zx3Qd6BvT2fg';
const _stage = 'k_h9UkMe1WsY7o', _failed = 'k_P2jXn8Ga4VtC', _lost = 'k_mB6rEq0Kz5Dy', _plan = 'k_S7wLc3FhN9iu';
const _later = 'k_Yt5bNs2KdW0r', _heldWords = 'k_Nf6hWq9Ez2Tb', _heldPicker = 'k_u3JxLs7Va5Gm';

String get _tomorrow =>
    '${DateTime.now().add(const Duration(days: 1)).toUtc().toIso8601String().substring(0, 11)}08:00';

/// The list that waits on the owner, over one stand-in Mac.
class _Desk {
  _Desk() {
    desk = again();
    addTearDown(desk.dispose);
  }

  final setup = Setup();
  late final settings = Settings(Files(temporaryFolder()));
  final kept = Files(temporaryFolder());
  late final drafts = Drafts(kept);
  late final picker = StandInPicker()..folder = kept;
  late final NeedsDesk desk;

  /// As the app makes it when it opens.
  NeedsDesk again() => NeedsDesk(
    settings,
    drafts: drafts,
    picker: picker,
    pause: const Duration(milliseconds: 60),
  );

  Future<void> open() async {
    await setup.connect();
    desk.follow(setup.macs.all);
    await eventually(
      () => desk.rows.length == 10 && desk.putOff.isNotEmpty && desk.handled.total == 1,
      'reading the lists',
    );
  }

  /// It doesn't list what it holds.
  Future<void> openOlder() async {
    setup.mac.change('/phone/mac', (mac) => mac['features'] = <String>[]);
    await open();
    await eventually(() => setup.store.mac!.features.isEmpty);
  }

  /// How many pictures and files the phone has the bytes of.
  int get bytesKept => kept.names(Attached.folder).length;

  Matter matter(String key) => desk.known(setup.store.id, key)!;
  List<Json> sent(String path) => [for (final one in setup.mac.askedFor('POST', path)) one.fields];
  void say(NeedsItem item, [Json fields = const {}]) => setup.mac.say('needs', {'item': changed(item, fields)});
  void refuse(String path, String code) => setup.mac.refuses['${Call.base}$path'] = code;
  void gone(String key, {String? at}) =>
      setup.mac.say('needs_gone', {'key': key, 'how': 'Answered on the Mac.', 'at': ?at});

  /// The Mac holds these. The fixtures' went out on a day long gone.
  void holds({String? without, List<Json> also = const []}) {
    final page = fixtures.reads.firstWhere((read) => read.route == '/phone/needs/held').answer!;
    final items = [
      ...also,
      for (final item in listOf(page['items'], (item) => item))
        if (item['key'] != without) {...item, 'held': {...item['held']! as Json, 'until': _tomorrow}},
    ];
    setup.mac
      ..answers['${Call.base}/phone/needs/held'] = {...page, 'items': items, 'total': items.length}
      ..heldUntil = _tomorrow;
  }

  /// The question was answered on the Mac, which holds the answer. It says the question is gone before it says that.
  void holdsQuestion() {
    final item = changed(matter(_question).item, {
      'held': {
        'said': 'Cart. On phones',
        'until': _tomorrow,
        'files': [
          {'id': 51, 'name': 'Shop front.jpg'},
          {'id': 52, 'name': 'Prices.pdf'},
        ],
      },
    });
    holds(also: [item]);
    gone(_question);
    setup.mac.say('held', {});
  }

  Matter held(String key) => desk.matter(setup.store, desk.heldItem(key, setup.store)!);
  Set<String> get heldKeys => {for (final one in desk.held(setup.macs.all)) one.item.key};

  /// The fixtures' were closed on a day long gone.
  void closeToday(ClosedTodo item) {
    setup.mac
      ..answers['${Call.base}/phone/needs/closed'] = {
        'items': [changed(item, {'at': DateTime.now().toUtc().toIso8601String()})],
        'total': 1,
        'next': null,
      }
      ..say('needs_gone', {'key': 'k_closed', 'how': 'Closed.'});
  }

  ClosedTodo get cantDo => listOf(
    fixtures.reads.firstWhere((read) => read.route == '/phone/needs/closed').answer!['items'],
    ClosedTodo.new,
  ).first;
}

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  Future<_Desk> opened() async {
    final it = _Desk();
    await it.open();
    return it;
  }

  Future<_Desk> holding() async {
    final it = _Desk()..holds();
    await it.open();
    await eventually(() => it.heldKeys.length == 2, 'reading what it holds');
    return it;
  }

  group('the list', () {
    test('the most urgent lead, and the rest are grouped', () async {
      final it = await opened(), rows = it.desk.rows;
      final urgent = rows.takeWhile((row) => row.item.urgent), rest = rows.skip(urgent.length);
      expect(urgent, isNotEmpty);
      expect(rest.any((row) => row.item.urgent), isFalse);
      final since = [for (final row in rest) row.item.at];
      expect(since, [...since]..sort());
      expect(it.matter(_question).item.headline, 'Which page should it link from?');
      expect(it.matter(_question).item.quickOptions.map((one) => one.label), ['Cart', 'Account']);
      expect(it.matter(_todo).item.quickOptions, isEmpty);
      expect(
        [
          for (final key in [_question, _picker, _stage, _failed, _lost, _design, _plan, _todo])
            it.matter(key).item.kind.group,
        ],
        ['Agents waiting', 'Agents waiting', 'Stopped', 'Stopped', 'Stopped', 'Decide', 'Decide', 'Your to-dos'],
      );
    });

    test('a list that can’t be read says so', () async {
      final it = _Desk();
      it.setup.mac.answers['${Call.base}/phone/needs'] = {'items': 'none'};
      await it.setup.connect();
      it.desk.follow(it.setup.macs.all);
      await eventually(() => it.desk.items.unreadable.isNotEmpty);
      expect(it.desk.items.isLoading, isFalse, reason: 'It doesn’t look as if it’s still coming');
      it.setup.mac.answers.clear();
      await it.desk.refresh();
      expect(it.desk.items.unreadable, isEmpty);
      expect(it.desk.rows, isNotEmpty);
    });

    test('an item is found by its key', () async {
      final it = _Desk();
      await it.setup.connect();
      final store = it.setup.store;
      expect((await it.desk.find(_design, store))?.ref, 'T14');
      expect((await it.desk.find(_later, store))?.ref, 'H6', reason: 'The put off ones too');
      expect(await it.desk.find('k_gone', store), isNull);
    });
  });

  group('questions', () {
    test('an option is sent and the item leaves in place', () async {
      final it = await opened(), matter = it.matter(_question), place = it.desk.rows.indexOf(matter);
      expect(matter.isReady, isFalse);
      matter.choose(0);
      expect((matter.isReady, matter.answer), (true, 'Cart'));
      matter.choose(1);
      expect(matter.answer, 'Account', reason: 'One option at a time');
      await matter.send();
      expect((matter.outcome, matter.said), (Outcome.sent, 'Account'));
      expect(it.desk.rows[place], same(matter), reason: 'It says how it ended where it was');
      expect(it.desk.next(after: matter), isNot(same(matter)));
      expect(it.sent('/tasks/12/answer').single, allOf(
        containsPair('text', 'Account'),
        containsPair('for', _question),
        containsPair('when', 'now'),
      ));
      await eventually(() => !it.desk.rows.contains(matter));
    });

    test('own words are an answer too', () async {
      final it = await opened(), matter = it.matter(_question)..write('  \n');
      expect(matter.isReady, isFalse);
      matter.write('From the footer');
      await matter.send();
      expect(it.sent('/tasks/12/answer').single['text'], 'From the footer');
    });

    test('every part needs an answer', () async {
      final it = await opened(), matter = it.matter(_question);
      final one = matter.item.ask!.questions.single;
      it.say(matter.item, {
        'ask': {
          'picker': false,
          'questions': [
            one.json,
            {...one.json, 'question': 'Which colours?', 'multi': true},
          ],
        },
      });
      await eventually(() => matter.questions.length == 2);
      expect(matter.item.quickOptions, isEmpty, reason: 'Several parts are answered on the item’s page');
      matter.choose(0);
      expect(matter.isReady, isFalse);
      matter
        ..choose(0, question: 1)
        ..choose(1, question: 1);
      expect(matter.isReady, isTrue);
      expect(matter.draft.picks[1], {0, 1});
      expect(matter.answer, allOf(contains('Cart'), contains('Account'), contains('\n')));
      matter.choose(0, question: 1);
      expect(matter.draft.picks[1], {1}, reason: 'A second tap takes it back');
    });

    test('an older Mac’s picker takes only its own options', () async {
      final it = await opened(), matter = it.matter(_picker);
      final can = [
        for (final what in matter.item.json['can']! as List<Object?>)
          if (what != 'pick_words' && what != 'pick_later') what,
      ];
      it.say(matter.item, {'can': can});
      await eventually(() => !matter.takesWords);
      matter.choose(1);
      expect(matter.morning, isNull);
      await matter.send();
      expect(matter.outcome, Outcome.sent);
      final body = it.sent('/tasks/13/pick').single;
      expect(body['answers'], [
        [1],
      ]);
      expect(body['other'] ?? body['when'], isNull, reason: 'Nothing it doesn’t know');
    });

    test('a picker takes words too', () async {
      final it = await opened(), matter = it.matter(_picker);
      expect(matter.takesWords, isTrue);
      matter.write('Both, for now');
      expect((matter.isReady, matter.answer), (true, 'Both, for now'));
      matter.choose(1);
      expect(matter.draft.words[0], isNull);
      expect(matter.draft.picks[0], {1}, reason: 'One or the other');
      matter.choose(1);
      expect(matter.draft.words[0], 'Both, for now', reason: 'What was typed isn’t thrown away');
      matter
        ..choose(0)
        ..write('Neither ');
      expect(matter.draft.picks[0], isNull);
      await matter.send();
      expect(matter.outcome, Outcome.sent);
      final body = it.sent('/tasks/13/pick').single;
      expect(body['other'], ['Neither']);
      expect(body['answers'], [<int>[]]);
    });
  });

  group('pictures and files', () {
    const photo = PickFrom.camera, file = PickFrom.files;
    const answer12 = '/tasks/12/answer', answer15 = '/tasks/15/answer';
    List<String> names(List<Attached> all) => [for (final one in all) one.name];

    test('get to the Mac first, and the answer names them', () async {
      final it = await opened(), matter = it.matter(_question)..choose(0);
      await matter.attach(photo);
      await matter.attach(file);
      expect(names(matter.attached), ['Photo 1.png', 'Speaker plan.pdf']);
      expect(it.bytesKept, 2);
      await matter.send();
      expect(matter.outcome, Outcome.sent);
      final sent = it.sent(answer12).single;
      expect(sent['files'], [for (final id in it.setup.mac.received.keys) id]);
      expect(sent['files'], hasLength(2));
      expect(sent['keep'], isEmpty);
      expect(it.bytesKept, 0, reason: 'The Mac has them now');
    });

    test('aren’t named by an answer without any', () async {
      final it = await opened(), matter = it.matter(_question)..choose(0);
      await matter.send();
      expect(it.sent(answer12).single.keys, isNot(anyOf(contains('files'), contains('keep'))));
    });

    test('go along with a design that’s sent back, and with a to-do', () async {
      final it = await opened(), design = it.matter(_design), todo = it.matter(_todo);
      await design.attach(photo);
      design.draft = design.draft.copyWith(note: 'Bigger');
      await design.sendBack();
      expect(it.sent('/tasks/14/design/changes').single['files'], hasLength(1));
      await todo.attach(file);
      await todo.markDone();
      expect([design.outcome, todo.outcome], [Outcome.sentBack, Outcome.done]);
      final did = it.setup.mac.asked.where((one) => one.target.endsWith('/did')).single.fields;
      expect(did['files'], hasLength(1));
      expect(did.containsKey('keep'), isFalse);
    });

    test('stay with the words when it isn’t sent, and don’t go twice', () async {
      final it = await opened(), matter = it.matter(_question)..write('The cart');
      await matter.attach(photo);
      it.refuse(answer12, 'failed');
      await matter.send();
      expect(matter.answer, 'The cart');
      expect(names(matter.attached), ['Photo 1.png']);
      expect(matter.deed.failure?.act, Doing.send);
      it.setup.mac.refuses.clear();
      await matter.deed.again();
      expect(matter.outcome, Outcome.sent);
      expect(it.setup.mac.received, hasLength(1));
      final [first, second] = it.sent(answer12);
      expect(second, first, reason: 'The very same action, so it can’t be done twice');
    });

    test('that the Mac let go of are said, and go again', () async {
      final it = await opened(), matter = it.matter(_question)..write('The cart');
      await matter.attach(photo);
      it.refuse(answer12, 'conflict');
      await matter.send();
      expect(matter.deed.failure?.act, Doing.send);
      expect(names(matter.attached), ['Photo 1.png']);
      it.setup.mac.refuses.clear();
      await matter.send();
      final [first, second] = it.sent(answer12);
      expect(second['files'], isNot(first['files']));
      expect(matter.outcome, Outcome.sent);
    });

    test('taken off after they got there are dropped on the Mac', () async {
      final it = await opened(), matter = it.matter(_question)..write('The cart');
      await matter.attach(photo);
      it.refuse(answer12, 'failed');
      await matter.send();
      it.setup.mac.refuses.clear();
      matter.takeOff(matter.attached.single);
      expect(matter.deed.failure, isNull);
      await eventually(() => it.sent('/phone/files/1/drop').length == 1, 'dropping it');
      await matter.send();
      final last = it.sent(answer12).last;
      expect([last['files'], last['keep']], [null, isEmpty]);
    });

    test('that went with a held answer go along when it’s sent now', () async {
      final it = await holding(), matter = it.held(_heldWords);
      expect([for (final one in matter.heldFiles) one.title], ['Shop front.jpg']);
      await matter.sendHeld();
      final sent = it.sent(answer15).single;
      expect([sent['when'], sent['keep'], sent['files']], ['now', [41], null]);
      expect(matter.outcome, Outcome.sent);
    });

    test('of an answer scheduled here are kept by the Mac’s own ids', () async {
      final it = await holding(), matter = it.matter(_question)..choose(0);
      await matter.attach(photo);
      await matter.send(AnswerWhen.morning);
      expect((matter.isHeld, it.bytesKept), (true, 0));
      final kept = matter.heldFiles.single.id, upload = it.setup.mac.received.keys.single;
      expect(kept, isNot(upload));
      await matter.sendHeld();
      final sent = it.sent(answer12).last;
      expect([sent['keep'], sent['files']], [[kept], null]);
    });

    test('of a held answer are in the box after Change, and others can go beside them', () async {
      final it = await holding(), matter = it.held(_heldWords);
      await matter.change();
      expect(names(matter.attached), ['Shop front.jpg']);
      await matter.attach(file);
      await matter.send();
      final sent = it.sent(answer15).single;
      expect([sent['keep'], sent['files']], [[41], it.setup.mac.received.keys.toList()]);
    });

    test('of a held answer that are taken off are only left out', () async {
      final it = await holding(), matter = it.held(_heldWords);
      await matter.change();
      matter.takeOff(matter.attached.single);
      await matter.send();
      final sent = it.sent(answer15).single;
      expect([sent['keep'], sent['files']], [isEmpty, null]);
      expect(it.setup.mac.asked.where((one) => one.target.endsWith('/drop')), isEmpty);
    });

    test('of a held answer are there when the app opens again', () async {
      final it = await holding(), first = it.matter(_question)..choose(0);
      await first.attach(photo);
      await first.send(AnswerWhen.morning);
      final id = first.heldFiles.single.id;
      final again = it.again();
      addTearDown(again.dispose);
      final held = again.held(it.setup.macs.all).firstWhere((one) => one.item.key == _question);
      expect([for (final one in held.files) (one.id, one.name)], [(id, 'Photo 1.png')]);
      final matter = again.matter(it.setup.store, held.item);
      await matter.change();
      expect([for (final one in matter.attached) one.there?.one.id], [id]);
      await matter.send();
      expect(it.sent(answer12).last['keep'], [id]);
    });

    test('aren’t for a Mac that doesn’t take them', () async {
      final it = _Desk();
      await it.openOlder();
      final matter = it.matter(_question)..choose(0);
      expect(matter.canAttach, isFalse);
      await matter.send();
      expect(it.sent(answer12).single.keys, isNot(anyOf(contains('files'), contains('keep'))));
    });

    test('an answer saved by an older version of the app has none', () async {
      final it = await holding(), saved = it.desk.held(it.setup.macs.all).first.json..remove('files');
      expect(HeldAnswer.from(saved).files, isEmpty);
    });
  });

  group('held until work hours', () {
    test('what its Mac holds is shown, wherever it was answered', () async {
      final it = await holding();
      expect(it.heldKeys, {_heldWords, _heldPicker});
      expect(it.held(_heldWords).said, 'The shop, not a person.');
      expect((await it.desk.find(_heldPicker, it.setup.store))?.ref, 'T16');
      final matter = it.held(_heldPicker);
      expect((matter.isHeld, matter.canTakeBack), (true, true));
      // It was taken back on the Mac.
      it.holds(without: _heldPicker);
      it.say(matter.item, {'held': null});
      it.setup.mac.say('held', {});
      await eventually(() => it.heldKeys.length == 1 && matter.outcome == null);
    });

    test('one the Mac took while the app was open is sent now, files and all', () async {
      final it = await opened(), matter = it.matter(_question)..write('Half an ans');
      it.holdsQuestion();
      await eventually(() => it.heldKeys.contains(_question) && matter.isHeld);
      expect(it.held(_question), same(matter));
      expect((matter.canTakeBack, matter.said), (true, 'Cart. On phones'));
      expect([for (final one in matter.heldFiles) one.title], ['Shop front.jpg', 'Prices.pdf']);
      await matter.sendHeld();
      final sent = it.sent('/tasks/12/answer').single;
      expect([sent['text'], sent['when'], sent['keep']], ['Cart. On phones', 'now', [51, 52]]);
      expect(matter.outcome, Outcome.sent);
    });

    test('one the Mac took while the app was open is changed, files and all', () async {
      final it = await opened(), matter = it.matter(_question);
      it.holdsQuestion();
      await eventually(() => matter.isHeld);
      await matter.change();
      expect((matter.outcome, matter.answer), (null, 'Cart. On phones'));
      expect([for (final one in matter.attached) one.there?.one.id], [51, 52]);
      await matter.send();
      expect(it.sent('/tasks/12/answer').single['keep'], [51, 52]);
    });

    test('one the Mac took while an answer was on its way from here is still held', () async {
      final it = await opened(), matter = it.matter(_question)..write('The cart');
      final kept = it.setup.mac.holdsFiles = Completer<void>();
      await matter.attach(PickFrom.photos);
      it.refuse('/tasks/12/answer', 'already_handled');
      final sending = matter.send();
      await eventually(() => matter.isUploading);
      it.holdsQuestion();
      await eventually(() => it.heldKeys.contains(_question));
      if (!kept.isCompleted) kept.complete();
      await sending;
      expect((matter.isHeld, matter.said), (true, 'Cart. On phones'));
    });

    test('one that was sent from the Mac went', () async {
      final it = await holding(), matter = it.held(_heldWords);
      it.holds(without: _heldWords);
      it.setup.mac.say('held', {});
      await eventually(() => matter.outcome == Outcome.sent && it.heldKeys.single == _heldPicker);
    });

    test('one is changed', () async {
      final it = await holding(), words = it.held(_heldWords), picker = it.held(_heldPicker);
      it.refuse('/tasks/15/take-back', 'failed');
      await words.change(then: () => fail('It’s still held'));
      expect((words.isHeld, words.deed.failure?.act), (true, Doing.takeBack));
      it.setup.mac.refuses.clear();
      var told = 0;
      await words.change(then: () => told++);
      expect((told, words.outcome, words.answer), (1, null, 'The shop, not a person.'));
      expect(it.heldKeys, isNot(contains(_heldWords)));
      await picker.change();
      expect(picker.draft.words[0], 'Five years, as the law asks.');
      expect(picker.isReady, isTrue);
    });

    test('one goes out now', () async {
      final it = await holding(), words = it.held(_heldWords), picker = it.held(_heldPicker);
      await words.sendHeld();
      await picker.sendHeld();
      expect([words.outcome, picker.outcome], [Outcome.sent, Outcome.sent]);
      expect(it.heldKeys, isEmpty);
      final answer = it.sent('/tasks/15/answer').single, pick = it.sent('/tasks/16/pick').single;
      expect((answer['text'], answer['when']), ('The shop, not a person.', 'now'));
      expect(pick['other'], ['Five years, as the law asks.']);
      expect(pick['when'], isNull);
    });

    test('one that went out meanwhile is not a failure', () async {
      final it = await holding(), matter = it.held(_heldWords);
      it.refuse('/tasks/15/take-back', 'conflict');
      await matter.change(then: () => fail('It went'));
      expect((matter.outcome, matter.deed.failure), (Outcome.sent, null));
      expect(it.heldKeys, isNot(contains(_heldWords)));
    });

    test('one scheduled here comes back as it was', () async {
      final it = await holding(), matter = it.matter(_picker)..choose(1);
      final draft = matter.draft;
      await matter.send(AnswerWhen.morning);
      expect((matter.isHeld, matter.draft), (true, const Draft()));
      expect(it.heldKeys, contains(_picker));
      expect(it.sent('/tasks/13/pick').single['when'], 'morning');
      await matter.change();
      expect((matter.outcome, matter.draft), (null, draft));
      expect(it.heldKeys, isNot(contains(_picker)));
    });

    test('its parts are found in its words', () {
      Question ask(String? header, List<String> labels, {bool multi = false}) => Question({
        'question': 'Which?',
        'header': header,
        'multi': multi,
        'options': [
          for (final label in labels) {'label': label},
        ],
      });
      final one = ask(null, ['Cart', 'Cart, small']), many = ask('Where', ['Cart', 'Account'], multi: true);
      Draft read(String said, List<Question> questions) => Draft.parse(said, null, questions);
      Draft draft([Map<int, Set<int>> picks = const {}, Map<int, String> words = const {}]) =>
          Draft(picks: picks, words: words);
      expect(read('Cart', [one]), draft({0: {0}}));
      expect(read('Cart, small. On phones', [one]), draft({0: {1}}, {0: 'On phones'}));
      expect(read('Cartoon', [one]), draft({}, {0: 'Cartoon'}));
      expect(read('Anything', []), draft({}, {0: 'Anything'}));
      expect(read('Which?: Cart\nWhere: Cart, Account. Both', [one, many]), draft({0: {0}, 1: {0, 1}}, {1: 'Both'}));
      expect(read('Neither', [one, many]), draft({}, {0: 'Neither'}));
    });

    HeldAnswer held(_Desk it, Duration after) {
      final store = it.setup.store, at = store.onItsClock(DateTime.now().add(after));
      return HeldAnswer.make(store, it.matter(_question).item, 'Cart', at.toIso8601String().substring(0, 16))!;
    }

    test('an older Mac’s is remembered until it goes out', () async {
      final it = _Desk();
      await it.openOlder();
      final answer = held(it, const Duration(days: 1)), macs = it.setup.macs.all;
      it.desk.hold(answer);
      expect(it.desk.held(macs).single.said, 'Cart');
      expect(it.desk.held([]), isEmpty, reason: 'Only of the Macs that are shown');
      final again = it.again();
      addTearDown(again.dispose);
      expect(again.held(macs).single.id, answer.id, reason: 'It’s still there when the app opens again');
      final same = again.matter(it.setup.store, answer.item);
      expect(same.outcome, Outcome.scheduled(answer.time));
      expect(same.canTakeBack, isFalse, reason: 'An older Mac doesn’t let go of it');
      it.desk.release(answer.id);
      expect(it.desk.held(macs), isEmpty);
    });

    test('one that went out isn’t shown as held', () async {
      final it = _Desk();
      await it.openOlder();
      it.desk.hold(held(it, const Duration(minutes: -2)));
      expect(it.desk.held(it.setup.macs.all), isEmpty);
      await eventually(() => (it.settings['held-answers']! as List<Object?>).isEmpty);
    });
  });

  group('each other kind', () {
    test('a design is sent back', () async {
      final it = await opened(), matter = it.matter(_design);
      matter.draft = matter.draft.copyWith(note: ' Make the balance bigger ');
      await matter.sendBack();
      expect((matter.outcome, matter.draft.note), (Outcome.sentBack, ''));
      expect(it.sent('/tasks/14/design/changes').single['note'], 'Make the balance bigger');
    });

    test('a design is approved', () async {
      final it = await opened(), matter = it.matter(_design);
      await matter.approve();
      expect(matter.outcome, Outcome.approved);
      expect(it.sent('/tasks/14/design/approve'), hasLength(1));
    });

    test('a to-do waits on someone', () async {
      final it = await opened(), matter = it.matter(_todo);
      matter.draft = matter.draft.copyWith(who: 'Sam');
      await matter.wait('2027-01-08');
      expect(matter.outcome, const Outcome.waiting('Sam'));
      final body = it.sent('/tasks/4/owner-answer').single;
      expect((body['note'], body['until'], body['answer']), ('Sam', '2027-01-08', 'waiting'));
    });

    test('a to-do is done', () async {
      final it = await opened(), matter = it.matter(_todo);
      await matter.markDone();
      expect(matter.outcome, Outcome.done);
      expect(it.sent('/tasks/4/did'), hasLength(1));
    });

    test('one that can’t be done leaves at once and can be undone', () async {
      final it = await opened(), matter = it.matter(_todo), desk = it.desk;
      expect(matter.can(Can.cantDo), isTrue);
      expect(matter.item.steps, hasLength(3));
      ClosedTodo? closed;
      desk.didAct = () => fail('What came before can still be undone');
      await matter.close(ClosedHow.cantDo, then: (item) => closed = item);
      expect(desk.rows, isNot(contains(matter)));
      expect((closed?.ref, closed?.how), ('H4', ClosedHow.cantDo));
      expect(it.sent('/tasks/4/owner-answer').single['answer'], 'cant_do');
      it.refuse('/tasks/4/owner-reopen', 'failed');
      await desk.closed.undo(closed!, it.setup.store);
      final entry = desk.closed.rows.first;
      expect(entry.item.ref, 'H4', reason: 'It says so though its Mac hasn’t listed it');
      expect(entry.deed.failure?.act, Doing.reopen);
      it.setup.mac.refuses.clear();
      await entry.deed.again();
      expect(it.sent('/tasks/4/owner-reopen'), hasLength(2));
      expect(desk.closed.rows.where((one) => one.item.ref == 'H4'), isEmpty);
    });

    test('an older Mac can’t reopen', () async {
      final it = _Desk();
      await it.openOlder();
      final matter = it.matter(_todo);
      await matter.close(ClosedHow.notNeeded, then: (_) => fail('There’s no way to undo it'));
      expect(matter.outcome, Outcome.notNeeded);
      expect(it.desk.rows, contains(matter), reason: 'It says how it ended first');
      expect(it.desk.closed.rows, isEmpty);
    });

    test('what stopped goes on', () async {
      final it = await opened();
      final [stage, failed, lost, plan] = [
        for (final key in [_stage, _failed, _lost, _plan]) it.matter(key),
      ];
      Iterable<bool> faces(String path) => it.setup.mac.askedFor('POST', path).map((one) => one.face);
      await stage.carryOn();
      expect((stage.outcome, faces('/goals/5/waves/1/continue').single), (Outcome.continued, false));
      await failed.tryAgain();
      expect(failed.outcome, Outcome.tryingAgain);
      await lost.restart();
      expect((lost.outcome, faces('/tasks/22/resume').single), (Outcome.restarted, true));
      await plan.run();
      expect(plan.outcome, isNotNull);
      expect(faces('/goals/8/run').single, isTrue);
    });

    test('a goal goes on without what failed', () async {
      final it = await opened(), failed = it.matter(_failed);
      await failed.skip(it.matter(_stage).item);
      expect(failed.outcome, Outcome.skipped);
      expect(it.sent('/goals/5/waves/1/continue').single['for'], _stage);
    });
  });

  group('closed today', () {
    test('one is reopened, and closed again', () async {
      final it = await opened(), desk = it.desk;
      expect(desk.closed.rows, isEmpty, reason: 'Only today’s');
      it.closeToday(it.cantDo);
      await eventually(() => desk.closed.rows.length == 1);
      final entry = desk.closed.rows.single;
      expect((entry.item.how, entry.item.ref), (ClosedHow.cantDo, 'H8'));
      var told = 0;
      await entry.reopen(then: () => told++);
      expect(told, 1);
      expect(desk.closed.rows, isEmpty);
      expect(it.sent('/tasks/8/owner-reopen'), hasLength(1));

      // Its Mac lists it under another key than before, and Undo closes that one.
      it.say(it.matter(_todo).item, {'ref': 'H8'});
      await eventually(() => desk.items.rows.any((one) => one.item.ref == 'H8'));
      await desk.closeAgain(entry.item, it.setup.store);
      final body = it.sent('/tasks/8/owner-answer').single;
      expect((body['for'], body['answer']), (_todo, 'cant_do'));
    });

    test('one reopened somewhere else is not a failure', () async {
      final it = await opened(), desk = it.desk;
      it.closeToday(it.cantDo);
      await eventually(() => desk.closed.rows.isNotEmpty);
      final entry = desk.closed.rows.single;
      it.refuse('/tasks/8/owner-reopen', 'conflict');
      await entry.reopen(then: () => fail('It wasn’t opened from here'));
      expect(entry.deed.failure, isNull);
      expect(desk.closed.rows, isEmpty);
    });
  });

  group('put off', () {
    test('and back', () async {
      final it = await opened(), matter = it.matter(_question);
      var told = 0;
      await matter.putOff(PutOff.minutes(60), then: () => told++);
      expect(told, 1);
      expect(it.desk.rows, isNot(contains(matter)));
      expect(it.sent('/alerts/task%3AT12/snooze').single['mins'], 60);
      await matter.bringBack();
      expect(it.desk.rows, contains(matter));
      await matter.putOff(PutOff.back);
      expect(it.sent('/alerts/task%3AT12/snooze').last['until'], 'back');
    });

    test('until the owner is back', () async {
      final it = await opened();
      await eventually(() => it.desk.putOff.length == 2);
      final later = it.desk.putOff.firstWhere((one) => one.item.ref == 'H7').item.later!;
      expect(later.line(null), 'Back when you are');
      expect(later.again, PutOff.back, reason: 'Undo puts it off the same way');
    });

    test('what’s brought back takes its place at once', () async {
      final it = await opened(), matter = it.desk.putOff.first;
      expect(matter.key, _later);
      expect(it.desk.rows, isNot(contains(matter)));
      await matter.bringBack();
      expect(it.desk.putOff, isNot(contains(matter)));
      expect(it.desk.rows, contains(matter), reason: 'Before its Mac lists it again');
      final since = [
        for (final row in it.desk.rows)
          if (!row.item.urgent) row.item.at,
      ];
      expect(since, [...since]..sort());
    });

    // The phone was away while its Mac put it off.
    test('an item is as its Mac lists it now', () async {
      final it = await opened(), matter = it.matter(_question);
      it.setup.mac.answers['${Call.base}/phone/needs?later=1'] = {
        'items': [changed(matter.item, {'later': it.desk.putOff.first.item.later!.json})],
        'total': 1,
        'next': null,
      };
      await it.desk.refresh();
      expect(matter.isPutOff, isTrue);
      expect(it.desk.rows, isNot(contains(matter)));
      expect(it.desk.putOff, contains(matter));
    });
  });

  group('what goes wrong', () {
    test('a refusal keeps the answer, and trying again asks the same', () async {
      final it = await opened(), matter = it.matter(_question)..choose(0);
      it.refuse('/tasks/12/answer', 'failed');
      await matter.send();
      expect((matter.outcome, matter.deed.failure?.act, matter.answer), (null, Doing.send, 'Cart'));
      it.setup.mac.refuses.clear();
      await matter.deed.again();
      expect((matter.outcome, matter.deed.failure), (Outcome.sent, null));
      final [first, second] = [for (final body in it.sent('/tasks/12/answer')) body['request_id']];
      expect(first, second, reason: 'The Mac can tell it’s the same one');
    });

    test('changing the answer forgets the failure', () async {
      final it = await opened(), matter = it.matter(_question)..choose(0);
      it.refuse('/tasks/12/answer', 'failed');
      await matter.send();
      matter.choose(1);
      expect(matter.deed.failure, isNull, reason: 'Trying again would send what isn’t chosen any more');
    });

    test('nothing is asked of a lost Mac', () async {
      final it = await opened(), matter = it.matter(_question);
      it.setup.mac
        ..answersAt = {}
        ..drop();
      await eventually(() => it.setup.store.isGone);
      expect(matter.isOff, isTrue);
      expect(it.desk.rows, isNotEmpty, reason: 'What was read stays');
      matter.choose(0);
      expect(matter.answer, 'Cart', reason: 'It can still be put together');
    });
  });

  group('handled somewhere else', () {
    test('it says so in place', () async {
      final it = await opened(), matter = it.matter(_question)..write('Half an ans');
      final place = it.desk.rows.indexOf(matter);
      it.gone(_question);
      await eventually(() => matter.outcome != null);
      expect(matter.outcome!.isElsewhere, isTrue);
      expect(matter.outcome!.words, startsWith('Answered on Studio at '));
      expect(matter.draft.words[0], 'Half an ans', reason: 'What was typed isn’t thrown away');
      expect(it.desk.rows[place], same(matter));
      await eventually(() => !it.desk.rows.contains(matter));
    });

    test('it says when it was handled, not when that was heard', () async {
      final it = await opened(), matter = it.matter(_question), at = DateTime.utc(2026, 9, 21, 14, 13, 20);
      it.gone(_question, at: at.toIso8601String());
      await eventually(() => matter.outcome != null);
      expect(matter.outcome, Outcome.elsewhere('Answered on the Mac.', mac: 'Studio', at: at));
    });

    test('an answer that came too late is not a failure', () async {
      final it = await opened(), matter = it.matter(_question)..choose(0);
      it.refuse('/tasks/12/answer', 'already_handled');
      await matter.send();
      expect((matter.outcome?.isElsewhere, matter.deed.failure), (true, null));
    });

    test('it waits again', () async {
      final it = await opened(), matter = it.matter(_question);
      it.gone(_question);
      await eventually(() => matter.outcome != null);
      it.say(matter.item);
      await eventually(() => matter.outcome == null && it.desk.rows.contains(matter));
    });
  });

  test('a question handled for the owner is pulled back', () async {
    final it = await opened(), entry = it.desk.handled.rows.single;
    expect((entry.item.canPull, entry.isPulled), (true, false));
    it.refuse('/handled/40/pull-back', 'failed');
    await entry.pullBack();
    expect((entry.isPulled, entry.deed.failure?.act), (false, Doing.pullBack));
    it.setup.mac.refuses.clear();
    await entry.deed.again();
    expect(entry.isPulled, isTrue);
    expect(it.desk.handled.rows.single, same(entry), reason: 'It stays, to say where it went');
  });
}
