import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/act.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/api/read.dart';
import 'package:taskboard_phone/connect/wire.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/later.dart';
import 'package:taskboard_phone/models/work.dart';
import 'package:taskboard_phone/stand_in/fixtures.dart';

import 'spy.dart';
import 'support.dart';

/// What the app asks for and can read, against every fixture of docs/PHONE-API.md.
void main() {
  test('reads every answer', () {
    final all = {for (final read in fixtures.reads) read.target: read};

    /// Checks that no field of the answer is dropped. Of the routes the Mac's own window reads too, the app takes
    /// only what it shows, so `whole` is false.
    void check(Read<Object?> read, {bool whole = true, List<String> unknown = const []}) {
      final fixture = all.remove(read.target);
      expect(fixture, isNotNull, reason: read.target);
      final answer = Spy(fixture!.answer!);
      read.of(answer);
      if (whole) expect(answer.unread, unknown, reason: read.target);
    }

    check(Read.mac);
    check(Read.me);
    check(ListRead.projects.page());
    check(ListRead.needs().page());
    check(ListRead.needs(later: true, project: 'webapp').page());
    // It doesn't show a reply's files, or send any, yet.
    check(ListRead.held.page(), unknown: ['.items[0].held.files', '.items[1].held.files']);
    check(ListRead.closed.page());
    check(ListRead.goals(GoalState.running).page(limit: 1));
    check(ListRead.goals(GoalState.running).page(cursor: 'c_MTc5MDAwMDAwMA', limit: 1));
    check(Read.goal('G3'));
    check(ListRead.goalPlans.page());
    check(Read.goalPlan(6));
    check(Read.goalPlan(9));
    check(ListRead.tasks(goal: 'G3').page());
    check(
      ListRead.tasks(
        goal: 'G3',
        groups: {TaskGroup.needs, TaskGroup.working},
        wave: 1,
        words: 'card',
      ).page(),
    );
    check(ListRead.tasks(goal: 'none', state: TaskState.queued, project: 'webapp').page());
    check(Read.task('T11'));
    check(Read.task('T32'));
    check(ListRead.history(of: 'T11').page());
    check(ListRead.attachments(of: 'G3').page());
    check(ListRead.attachments(of: 'plan:9').page());
    check(Read.text(of: 'T11', field: 'detail', from: 4000));
    check(Read.text(of: 'plan:7', field: 'words', from: 4000));
    check(Read.text(of: 'k_Vb81nXw2RkCq', field: 'text', from: 4000));
    check(ListRead.ideas(project: 'webapp').page());
    // Its last block is of a kind this app doesn't know. It doesn't show an idea's or an issue's attachments yet.
    check(Read.idea('I4'), unknown: ['.report.report.blocks[3].text', '.attachments']);
    check(ListRead.backlog(project: 'webapp', kind: IssueKind.bug).page());
    check(Read.issue('B7'), unknown: ['.attachments']);
    check(Read.release('R9'));
    check(Read.release('unreleased', project: 'webapp'));
    check(ListRead.work(of: 'unreleased', project: 'webapp').page());
    check(Read.handled());
    check(Read.releases(project: 'webapp'), whole: false);
    check(Read.search('gift card', kind: 'goal'));
    check(Read.search('gift card', kind: 'task'), whole: false);
    check(Read.search('gift card', kind: 'issue'));
    check(Read.search('gift card', kind: 'idea'));
    // These two aren't JSON to read. The stream has its own tests.
    expect(all.values.map((read) => read.route), unorderedEquals(['/phone/events', '/tasks/files/:id']));
  });

  test('asks for every action the way the contract has it', () {
    final all = [...fixtures.actions];

    void check(Act<Object?> act) {
      final fixture = all.removeAt(0), body = jsonDecode(utf8.decode(act.call.body!)) as Json;
      expect(body['request_id'], act.id);
      expect((act.call.method, act.call.target), ('POST', fixture.target));
      expect(act.call.face, fixture.face, reason: fixture.target);
      expect({...body}..remove('request_id'), {...fixture.body!}..remove('request_id'), reason: fixture.target);
      if (fixture.status == 200) {
        act.of(fixture.answer!);
      } else {
        final refusal = Refused.from(Answer(fixture.status, const {}, utf8.encode(jsonEncode(fixture.answer))));
        expect(refusal.code, isNot(RefusalCode.unknown), reason: fixture.target);
      }
    }

    const question = 'k_Vb81nXw2RkCq', stage = 'k_h9UkMe1WsY7o', human = 'k_Zx3Qd6BvT2fg', design = 'k_Lw0eRr5Jm8Na';
    check(Act.answer('T12', question, 'Cart'));
    check(Act.answer('T12', question, 'The cart, under the total.', when: AnswerWhen.morning));
    expect(all.removeAt(0).body!['files'], [8]);
    check(Act.answer('T22', 'k_mB6rEq0Kz5Dy', 'Carry on'));
    check(Act.pick('T13', 'k_c4TzY7uPq1Hs', [[1]]));
    check(
      Act.pick('T13', 'k_c4TzY7uPq1Hs', [[]], other: ['Dollars now, euros by spring.'], when: AnswerWhen.morning),
    );
    check(Act.takeBack('T15', 'k_Nf6hWq9Ez2Tb'));
    check(Act.approveDesign('T14', design));
    check(Act.changeDesign('T14', design, 'Make the balance bigger.'));
    check(Act.did('H4', human, note: 'Test mode is on.'));
    check(Act.stillWaiting('H4', human, note: 'The bank', until: '2026-09-24'));
    check(Act.notNeeded('H4', human));
    check(Act.cantDo('H4', human));
    check(Act.reopen('H9'));
    check(Act.continueWave('G5', 1, stage, face: false));
    check(Act.continueWave('G5', 1, stage, face: true));
    check(Act.continueWave('G5', 1, stage, face: true));
    check(Act.continueWave('G6', 2, 'k_Hd4Ws8Nq2MzL', face: true));
    check(Act.putOff('task:T12', PutOff.minutes(60)));
    check(Act.putOff('stage:G5:1', PutOff.tomorrow));
    check(Act.putOff('task:H4', PutOff.after('G3')));
    check(Act.putOff('task:H6', PutOff.back));
    check(Act.dismiss('a_72'));
    check(Act.bringBack('task:H6'));
    check(Act.pullBack(40));
    check(Act.run('G8'));
    check(Act.run('G8', now: true, pastLimit: true));
    check(Act.run('G8', at: '2026-09-21T17:00'));
    check(Act.unscheduleGoal('G8'));
    check(Act.pause('G3'));
    check(Act.unpause('G3'));
    check(Act.restart('G3'));
    check(Act.stop(['T15']));
    check(Act.stop(['G3']));
    check(Act.newTask('Fix the footer links', detail: 'Two go nowhere.', project: 'webapp', start: false));
    check(Act.newTask('Fix the footer links', project: 'webapp', goal: 'G3', start: true, notBacklog: true));
    check(Act.start('T30'));
    check(Act.start('T30', at: '2026-09-21T17:00'));
    check(Act.unscheduleTask('T30'));
    check(Act.resume('T22', Resume.reopen));
    check(Act.tryAgain('T21'));
    const words = 'Email people when their order ships, with a link to track it.';
    check(Act.planWork(words, project: 'webapp', run: true));
    check(Act.planWork(words, project: 'webapp', run: false));
    check(Act.retryPlan(7, run: true));
    check(Act.retryPlan(7, words: 'Email people when an order ships.', run: false));
    check(Act.dropPlan(7));
    check(Act.dropGoal('G9'));
    check(Act.restoreGoal('G9'));
    check(Act.replanGoal('G9'));
    check(
      Act.newIdea(
        'Let people split a card between friends',
        detail: 'Two people should be able to spend one card.',
        project: 'webapp',
      ),
    );
    check(Act.answerIdea('I4', round: 9, question: 'who-pays', answer: 'The buyer'));
    check(Act.digIdea('I4', focus: 'How refunds would work', web: false));
    check(Act.stopIdea('I4'));
    check(Act.planIdea('I4'));
    check(Act.shelveIdea('I4'));
    check(Act.dropIdea('I4'));
    check(
      Act.newIssue(
        'The cart forgets a discount code',
        IssueKind.bug,
        project: 'webapp',
        detail: 'Go back from checkout and the code is gone.',
      ),
    );
    check(Act.promote('B7'));
    check(Act.settleHold('B7', approve: true));
    check(Act.dropIssue('B7', reason: 'The cart is being replaced.'));
    check(Act.reopenIssue('B7'));
    check(Act.cutRelease('v2.4.1', project: 'webapp', notes: 'Fixes the upload.'));
    check(Act.cutRelease('v2.5.0', project: 'webapp', after: ['G3']));
    check(Act.cancelRelease(project: 'webapp'));
    check(Act.workToday(until: '20:00'));
    check(Act.push('0' * 64, PushEnvironment.sandbox));
    check(Act.alerts({AlertKind.finished: false}));
    check(Act.leave());
    // Its body is the file itself. The contract says what that is in words.
    final picture = all.removeAt(0), told = queryOf(picture.target);
    final sending = Act.sendFile(told['name']!, Uint8List(24), sha256: told['sha256']!, id: told['request_id']!);
    expect((sending.call.method, sending.call.target), ('POST', picture.target));
    expect(sending.call.face, picture.face);
    expect(sending.call.body, Uint8List(24));
    expect(sending.of(picture.answer!), 5);
    check(Act.dropFile(5));
    check(
      Act.planWork(
        'Email people when their order ships, with a link to track it.',
        project: 'webapp',
        run: false,
        kind: PlanKind.auto,
        files: [5],
      ),
    );
    check(Act.planAs(9, PlanKind.goal));
    check(Act.newTask('Match the mockup', project: 'webapp', start: false, files: [6, 7]));
    check(
      Act.editTask(
        'T32',
        title: 'Email a tracking link',
        detail: 'Send it from the shipping job.',
        doneWhen: 'One email per order.',
        project: 'webapp',
        files: const [8],
        remove: const [22],
      ),
    );
    check(Act.dropTask('T32'));
    expect(all, isEmpty);
  });

  test('every request is one the contract lists', () {
    for (final (method, all) in [('GET', fixtures.reads), ('POST', fixtures.actions)]) {
      for (final one in all) {
        final routes = fixtures.routes.where((route) => route.method == method && route.takes(one.path));
        expect(routes.map((route) => route.path), contains(one.route));
      }
    }
  });

  test('reads every refusal', () {
    for (final json in fixtures.objects('errors')) {
      final answer = json['answer']! as Json, status = json['status']! as int;
      final headers = {
        for (final MapEntry(:key, :value) in ((json['headers'] ?? const <String, Object?>{}) as Json).entries)
          key.toLowerCase(): value! as String,
      };
      final refusal = Refused.from(Answer(status, headers, utf8.encode(jsonEncode(answer))));
      expect(wordFor(refusal.code), answer['code']);
      expect((refusal.status, refusal.text, refusal.now), (status, answer['error'], answer['now']));
      expect(
        [for (final match in refusal.matches) match.ref],
        [for (final match in (answer['matches'] ?? const <Object?>[]) as List<Object?>) (match! as Json)['ref']],
      );
      expect(refusal.wait, answer['code'] == 'slow_down' ? const Duration(minutes: 1) : isNull);
    }
  });

  test('gets by with a refusal it doesn’t know', () {
    final later = Refused.from(Answer(418, const {}, utf8.encode('{"error":"I am a teapot.","code":"teapot"}')));
    expect((later.code, later.text), (RefusalCode.unknown, 'I am a teapot.'));
    expect(Refused.from(Answer(502, const {}, utf8.encode('<html>'))).code, RefusalCode.unknown);
  });

  test('escapes what goes in a path or a query', () {
    expect(Read.search('a b&c+d').target, '/tasks/api/search?q=a%20b%26c%2Bd&limit=30');
    expect(Read.idea('../x').target, '/tasks/api/phone/ideas/..%2Fx');
    expect(pathOf(Read.search('a').target), '/tasks/api/search');
  });
}
