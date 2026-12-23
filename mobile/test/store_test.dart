import 'dart:convert';
import 'dart:io';
import 'dart:math';

import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/act.dart';
import 'package:taskboard_phone/api/call.dart';
import 'package:taskboard_phone/api/mac_client.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/api/read.dart';
import 'package:taskboard_phone/connect/mac_link.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/work.dart';
import 'package:taskboard_phone/stand_in/fixtures.dart';
import 'package:taskboard_phone/stand_in/keys.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/stand_in/surroundings.dart';
import 'package:taskboard_phone/store/contents.dart';
import 'package:taskboard_phone/store/files.dart';
import 'package:taskboard_phone/store/listing.dart';
import 'package:taskboard_phone/store/macs.dart';
import 'package:taskboard_phone/store/saved_copy.dart';

import 'support.dart';

/// What the app does with a Mac: asking, listing, saving, and several of them at once.
void main() {
  Matcher refused(RefusalCode code) => throwsA(isA<Refused>().having((one) => one.code, 'code', code));

  group('asking', () {
    test('nothing is kept to send later', () async {
      final setup = Setup(
        mac: StandInMac(fixtures)..answersAt = {},
        around: StandInSurroundings(onLocalNetwork: false),
        addresses: onlyLocal,
      );
      final store = await setup.add(), act = Act.pause('G3');
      await expectLater(store.perform(act), throwsA(const Unreachable(WhyNot.away)));
      setup.macs.foreground();
      await expectLater(store.perform(act), throwsA(const Unreachable(WhyNot.away)));
      setup.mac.answersAt = {StandInMac.local};
      setup.around.move(onLocalNetwork: true);
      await eventually(() => store.isConnected);
      await aWhile(200);
      expect(setup.mac.asked.map((one) => one.method).toSet(), {'GET'});
      await store.perform(act);
      expect(setup.count('POST', '/goals/3'), 1);
    });

    test('what got no answer isn’t sent again by itself', () async {
      final setup = Setup(), store = await setup.connect(), act = Act.pause('G3');
      setup.mac.losesAnswers = true;
      await expectLater(store.perform(act), throwsA(Trouble.lost));
      expect(setup.count('POST', '/goals/3'), 1);
      // The owner tries again: it's the same request, newly signed.
      setup.mac.losesAnswers = false;
      await store.perform(act);
      final sent = [...setup.mac.askedFor('POST', '/goals/3')];
      expect(sent, hasLength(2));
      expect(sent.first.body, sent.last.body);
      expect(sent.first.headers['X-Phone-Nonce'], isNot(sent.last.headers['X-Phone-Nonce']));
    });

    test('a clock that’s off', () async {
      final setup = Setup()..mac.ahead = 300000, store = await setup.connect();
      final asked = setup.mac.asked.length;
      await store.perform(Act.pause('G3'));
      expect(setup.mac.asked, hasLength(asked + 1), reason: 'It knows the Mac’s clock by now');
    });

    test('Face ID when the action or the Mac asks for it', () async {
      final setup = Setup(), store = await setup.connect();
      List<bool> faces(String path) => [for (final one in setup.mac.askedFor('POST', path)) one.face];
      await store.perform(Act.run('G8'));
      expect(faces('/goals/8/run'), [true]);
      await store.perform(Act.pause('G3'));
      expect(faces('/goals/3'), [false]);
      // The item said no Face ID, and it changed since.
      await store.perform(Act.continueWave('G6', 2, 'k_Hd4Ws8Nq2MzL', face: false));
      expect([for (final one in setup.mac.asked.where((one) => one.method == 'POST').skip(2)) one.face], [false, true]);
    });

    test('leaves a busy Mac alone', () async {
      final setup = Setup(), store = await setup.connect();
      setup.mac.refuses['/tasks/api/phone/me'] = 'slow_down';
      for (var i = 0; i < 3; i++) {
        await expectLater(store.read(Read.me), refused(RefusalCode.slowDown));
      }
      expect(setup.count('GET', '/phone/me'), 1);
    });

    test('takes no answer from another Mac', () async {
      final client = MacClient(
        mac: StandInMac.second,
        phone: StandInMac.phone,
        keys: StandInKeys(fixtures).pair,
        wire: StandInMac(fixtures),
      );
      await expectLater(client.send(Read.mac.call, to: StandInMac.local), throwsA(Trouble.unreadable));
    });
  });

  for (final whileConnected in [true, false]) {
    test('removed on the Mac ${whileConnected ? 'while connected' : 'while closed'}', () async {
      final setup = Setup(), mac = setup.mac;
      if (whileConnected) {
        await setup.connect();
        mac.say('removed', {});
      } else {
        await setup.add();
        mac.isPaired = false;
        setup.macs.foreground();
      }
      await eventually(() => setup.store.state == const Unpaired());
      await eventually(() => setup.world.copies.names(mac.id).isEmpty);
      // It stays listed, so it can be connected again, and asks nothing of the Mac until then.
      final macs = Macs(setup.world), asked = mac.asked.length;
      addTearDown(macs.background);
      expect(macs.all.single.state, const Unpaired());
      expect(macs.all.single.name, 'Studio');
      macs.foreground();
      await aWhile(100);
      expect(mac.asked, hasLength(asked));

      mac.isPaired = true;
      await macs.add(mac.record, await setup.world.keys.make());
      await eventually(() => macs.all.single.isConnected);
    });
  }

  group('the saved copy', () {
    test('opens with what was last shown', () async {
      final setup = Setup(), store = await setup.connect();
      final goals = store.goals(GoalState.running), goal = store.goal('G3'), needs = store.needs();
      await eventually(() => goals.isLoaded && goal.value != null && needs.isLoaded);
      setup.mac.say('goal', {'goal': changed(goals.rows.first, {'name': 'Gift cards, renamed'})});
      await eventually(() => goals.rows.first.name == 'Gift cards, renamed');
      setup.macs.background();

      // The app is opened again where the Mac can't be reached.
      setup.mac.answersAt = {};
      final again = Macs(setup.world).all.single;
      expect(again.mac, store.mac);
      expect(again.name, 'Studio');
      expect(again.goals(GoalState.running).rows, goals.rows);
      expect(again.goal('G3').value, goal.value);
      expect(again.needs().rows, needs.rows);
      expect(again.needs().total, needs.total);
      expect(again.goals(GoalState.finished).isLoaded, isFalse, reason: 'Never seen isn’t the same as empty');
    });

    /// The app may be closed at any moment, without a word.
    test('what’s gone isn’t saved', () async {
      final setup = Setup(), store = await setup.connect(), needs = store.needs();
      await eventually(() => needs.isLoaded);
      final first = needs.rows.first;
      setup.mac.say('needs_gone', {'key': first.key, 'how': 'answered'});
      await eventually(() => !needs.rows.contains(first));
      final saved = Macs(setup.world).all.single.needs();
      expect(saved.isLoaded, isTrue);
      expect(saved.rows, needs.rows);
    });

    test('keeps only so many pages', () {
      final files = Files(temporaryFolder());
      final copy = SavedCopy('mac_a', files), other = SavedCopy('mac_b', files)..write('/0', utf8.encode('b'));
      for (var page = 0; page < 305; page++) {
        copy.write('/$page', utf8.encode('$page'));
      }
      copy.prune();
      expect(files.names('mac_a'), hasLength(300));
      expect(copy.read('/304'), utf8.encode('304'));
      copy.clear();
      expect(files.names('mac_a'), isEmpty);
      expect(other.read('/0'), utf8.encode('b'));
    });

    test('a page that’s gone', () async {
      final setup = Setup(), store = await setup.connect(), task = store.task('T11');
      await eventually(() => task.value != null);
      setup.mac.refuses['/tasks/api/phone/tasks/11'] = 'not_found';
      setup.mac.say('task_gone', {'ref': 'T11'});
      await eventually(() => task.value == null);
      expect(store.saved.read(Read.task('T11').target), isNull);
    });

    /// The list is protected while the phone is locked, which a notification can wake the app in.
    test('a list of Macs that can’t be read isn’t written over', () async {
      final setup = Setup();
      await setup.add();
      final file = '${setup.folder.path}/records/macs.json', known = File(file).readAsBytesSync();
      Process.runSync('chmod', ['000', file]);
      final macs = Macs(setup.world);
      expect((macs.isLocked, macs.all.length, macs.needs), (true, 0, null));
      await expectLater(macs.add(setup.mac.record, await setup.world.keys.make()), throwsA(Trouble.locked));
      Process.runSync('chmod', ['600', file]);
      expect(File(file).readAsBytesSync(), known);
      macs.unlock();
      expect(macs.all.single.id, setup.mac.id);
    });
  });

  group('lists', () {
    test('rows follow the events', () async {
      final setup = Setup(), store = await setup.connect();
      final running = store.goals(GoalState.running), ready = store.goals(GoalState.ready);
      await eventually(() => running.isLoaded && ready.isLoaded);
      expect([for (final row in running.rows) row.ref], ['G3']);
      expect((running.total, running.hasMore), (2, true));
      // The last row that's loaded stays when it changes, with more to come after it.
      setup.mac.say('goal', {'goal': changed(running.rows.first, {'name': 'Gift cards, renamed'})});
      await eventually(() => running.rows.single.name == 'Gift cards, renamed');
      expect((running.total, running.hasMore), (2, true));
      await running.more();
      expect((running.rows.length, running.hasMore), (2, false));
      final reads = setup.count('GET', '/phone/goals');

      final later = changed(running.rows.last, {'updated_at': '2027-01-15T08:00:00Z'}), ref = later['ref']! as String;
      setup.mac.say('goal', {'goal': later});
      await eventually(() => running.rows.first.ref == ref, 'the one that changed last going first');
      expect(running.total, 2);

      setup.mac.say('goal', {
        'goal': {...later, 'state': 'ready'},
      });
      String refs(Listing<GoalRow> list) => [for (final row in list.rows) row.ref].join(' ');
      await eventually(() => refs(running) == 'G3' && refs(ready) == ref);
      expect((running.total, ready.total), (1, 1));
      setup.mac.say('goal_gone', {'ref': ref});
      await eventually(() => ready.rows.isEmpty && ready.total == 0);
      expect(setup.count('GET', '/phone/goals'), reads);
    });

    /// The order of what waits is the Mac's, so a new item means another read, and one that's gone doesn't.
    test('what waits keeps the Mac’s order', () async {
      final setup = Setup(), store = await setup.connect(), needs = store.needs();
      await eventually(() => needs.isLoaded);
      final first = needs.rows.first, count = needs.total;
      setup.mac.say('needs_gone', {'key': first.key, 'how': 'answered'});
      await eventually(() => needs.total == count - 1 && !needs.rows.contains(first));
      expect(setup.count('GET', '/phone/needs'), 1);
      setup.mac.say('needs', {'item': first.json});
      await eventually(() => needs.rows.first == first);
      expect(setup.count('GET', '/phone/needs'), 2);
    });

    group('what waits is read to its end', () {
      const path = '${Call.base}/phone/needs';

      /// A Mac where `count` things wait, a page at a time.
      Setup waiting(int count) {
        final answer = fixtures.reads.firstWhere((read) => read.route == '/phone/needs').answer!;
        final one = listOf(answer['items'], (item) => item).first;
        final all = [
          for (var n = 0; n < count; n++) {...one, 'key': 'k_$n'},
        ];
        final setup = Setup();
        setup.mac.tells = (route, target) {
          if (route.path != '/phone/needs') return null;
          final query = queryOf(target);
          final from = int.parse(query['cursor']?.substring(2) ?? '0');
          final end = min(from + int.parse(query['limit'] ?? '30'), count);
          return {'items': all.sublist(from, end), 'total': count, 'next': end < count ? 'c_$end' : null};
        };
        return setup;
      }

      test('and stays whole when it’s read again', () async {
        final setup = waiting(230), store = await setup.connect(), needs = store.needs(), seen = <int>{};
        needs.addListener(() => seen.add(needs.rows.length));
        await eventually(() => needs.isLoaded && !needs.hasMore);
        expect(seen, {30, 230}, reason: 'the first page doesn’t wait for the others');
        expect([for (final row in needs.rows) row.key], [for (var n = 0; n < 230; n++) 'k_$n']);

        seen.clear();
        await needs.refresh();
        expect(seen, {230});
        expect(needs.hasMore, isFalse);
      });

      test('and keeps what it had when a page doesn’t come', () async {
        final setup = waiting(130), store = await setup.connect(), needs = store.needs();
        await eventually(() => needs.isLoaded && !needs.hasMore);
        final tells = setup.mac.tells!;
        setup.mac.tells = (route, target) {
          // Only the first page still comes.
          queryOf(target).containsKey('cursor') ? setup.mac.refuses[path] = 'not_found' : setup.mac.refuses.remove(path);
          return tells(route, target);
        };
        await needs.refresh();
        expect(needs.trouble, isNotNull);
        expect((needs.rows.length, needs.hasMore), (130, false));
      });
    });
  });

  test('several Macs side by side', () async {
    final studio = StandInMac(fixtures), laptop = StandInMac(fixtures, id: StandInMac.second, name: 'Laptop');
    final world = standInWorld([studio, laptop], folder: temporaryFolder(), pace: quick), macs = Macs(world);
    addTearDown(macs.background);
    for (final mac in [studio, laptop]) {
      await macs.add(mac.record, await world.keys.make());
    }
    macs.foreground();
    await eventually(() => macs.all.every((store) => store.isConnected && store.mac != null));
    expect([for (final store in macs.all) store.name], ['Studio', 'Laptop']);

    final lists = [for (final store in macs.all) store.goals(GoalState.running)];
    await eventually(() => lists.every((list) => list.isLoaded));
    laptop.say('goal', {'goal': changed(lists.last.rows.first, {'name': 'On the laptop'})});
    await eventually(() => lists.last.rows.first.name == 'On the laptop');
    expect(lists.first.rows.first.name, 'Gift cards');

    // One going away leaves the other as it is.
    laptop
      ..answersAt = {}
      ..drop();
    await eventually(() => !macs.all.last.isConnected);
    expect(macs.all.first.isConnected, isTrue);
    expect(studio.streams, hasLength(1));
    List<String> ids(Macs macs) => [for (final store in macs.all) store.id];
    expect(ids(Macs(world)), [studio.id, laptop.id]);

    await macs.forget(laptop.id);
    expect(ids(macs), [studio.id]);
    expect(ids(Macs(world)), [studio.id]);
    expect(world.copies.names(laptop.id), isEmpty);
    expect(world.copies.names(studio.id), isNotEmpty);
  });
}
