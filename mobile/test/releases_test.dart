import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/macs/mac_words.dart';
import 'package:taskboard_phone/models/json.dart';
import 'package:taskboard_phone/models/mac.dart';
import 'package:taskboard_phone/models/releases.dart';
import 'package:taskboard_phone/releases/cut.dart';
import 'package:taskboard_phone/releases/cut_form.dart';

import 'support.dart';

void main() {
  final now = DateTime(2026, 12, 23, 21, 20);

  Json made(int id, String name, {bool? shipped = true, String? failed}) => {
    'id': id,
    'ref': 'R$id',
    'project': 'webapp',
    'name': name,
    'tasks': 3,
    'shipped': shipped,
    'cut_at': now.subtract(const Duration(minutes: 20)).toUtc().toIso8601String(),
    'failed_at': failed == null ? null : now.toUtc().toIso8601String(),
    'failed_reason': failed,
  };

  Releases releases(List<Json> made, {Json? pending, Json? dropped}) => Releases({
    'project': 'webapp',
    'on': true,
    'unreleased': 3,
    'releases': made,
    'pending': pending,
    'dropped': dropped,
  });

  Json pending(String name, {List<Json> after = const []}) =>
      {'project': 'webapp', 'name': name, 'after': after, 'now': after.isEmpty};

  group('a cut', () {
    test('that waits comes before the last one', () {
      final all = releases(
        [made(2, 'v2.0.0')],
        pending: pending('v2.1.0', after: [
          {'ref': 'G3', 'state': 'met', 'title': 'Checkout'},
          {'ref': 'G4', 'state': 'waiting', 'title': 'Search'},
          {'ref': 'G5', 'state': 'waiting', 'title': 'Photos'},
        ]),
      );
      expect(all.current!.words(now: now), 'Waiting for Search and 1 more');
      expect(all.last!.name, 'v2.0.0');
      expect(all.earlier.map((one) => one.name), ['v2.0.0']);
    });

    test('says how long it builds, when it failed and when it came out', () {
      expect(releases([made(1, 'v1', shipped: false)]).current!.words(now: now), 'Building, 20 min');
      expect(releases([made(1, 'v1', shipped: null, failed: 'No.')]).current!.words(now: now), 'Failed at 9:20 PM');
      final out = releases([made(1, 'v1')]);
      expect(out.current, isNull);
      expect(out.last!.words(now: now.add(const Duration(days: 1))), 'Out since yesterday');
    });

    test('that was dropped needs another try', () {
      final all = releases([made(1, 'v1')], dropped: {'name': 'v2', 'why': 'Its goal was stopped.'});
      expect((all.current!.state, all.current!.why), (CutState.failed, 'Its goal was stopped.'));
      expect(all.nextName, 'v2');
    });
  });

  test('the next name is one higher', () {
    expect(nameAfter('v2.4.9'), 'v2.4.10');
    expect(nameAfter('2026.09'), '2026.10');
    expect(nameAfter('v1.0-beta'), 'v1.1-beta');
    expect(nameAfter('Winter'), '');
  });

  group('the form', () {
    test('takes the next name, and keeps the owner’s', () {
      final form = CutForm('webapp')..take(releases([made(1, 'v1.0')]));
      expect(form.name, 'v1.1');
      form.name = 'v2.0';
      form.take(releases([made(1, 'v1.0')]));
      expect(form.name, 'v2.0');
    });

    test('starts over once another release came out', () {
      final form = CutForm('webapp')..take(releases([made(1, 'v1.0')]));
      form
        ..name = 'v2.0'
        ..waits = true
        ..choose('G3')
        ..take(releases([made(2, 'v1.5'), made(1, 'v1.0')]));
      expect((form.name, form.waits), ('v1.6', false));
      expect(form.goals, isEmpty);
    });

    test('wants a name that isn’t out, and a goal to wait for', () {
      final all = releases([made(2, 'v1.1', shipped: null, failed: 'No.'), made(1, 'v1.0')]);
      final form = CutForm('webapp')..take(all);
      expect(form.check(all), isNull);
      form.name = ' ';
      expect(form.check(all), CutTrouble.noName);
      form.name = 'v1.0';
      expect(form.check(all), CutTrouble.taken);
      form
        ..name = 'v1.2'
        ..waits = true;
      expect(form.check(all), CutTrouble.noGoal);
      form
        ..choose('G3')
        ..keep({'G4'});
      expect(form.check(all), CutTrouble.noGoal);
    });
  });

  group('a Mac’s hours', () {
    WorkHours hours(Json hours, {int goals = 0, DateTime? at}) => WorkHours(
      Mac({
        ...fixtureMac,
        'running': {'goals': goals, 'tasks': goals},
        'hours': {'on': true, 'open': false, 'span': '9:00 AM to 5:00 PM', ...hours},
      }),
      now: at ?? now,
    );

    test('say when they start again, and what still finishes', () {
      final closed = hours({'next_open': '2026-12-24T08:00'}, goals: 2);
      expect(closed.title, 'Closed until 8:00 AM');
      expect((closed.finishing, closed.span), ('2 goals are finishing', '9:00 AM to 5:00 PM'));
      expect(hours({'next_open': '2026-12-28T08:00'}).title, 'Closed until Monday at 8:00 AM');
    });

    test('offer only tonight’s times that are still ahead', () {
      expect(hours({}).choices, ['22:30', '23:30', '23:59']);
      expect(hours({}, at: DateTime(2026, 12, 23, 22, 30)).choices, ['23:30', '23:59']);
      expect(hours({'today_until': '22:30'}).choices, isEmpty);
      expect(hours({'today_until': '22:30'}).title, 'Working until 10:30 PM');
    });

    test('are nothing to change when they’re off', () {
      final always = hours({'on': false, 'open': true});
      expect(always.title, 'Always open');
      expect((always.finishing, always.span), (null, null));
      expect(always.choices, isEmpty);
    });
  });

  test('a limit says when it starts again', () {
    Usage usage(DateTime? at) =>
        Usage({'key': 'five_hour', 'label': '5h', 'pct': 62, 'resets_at': at?.toUtc().toIso8601String()});
    expect(usage(DateTime(2026, 12, 23, 23, 20)).resets(now: now), 'Resets at 11:20 PM');
    expect(usage(DateTime(2026, 12, 25, 9)).resets(now: now), 'Resets Friday at 9:00 AM');
    expect(usage(now.subtract(const Duration(minutes: 1))).resets(now: now), isNull);
    expect(usage(null).resets(now: now), isNull);
    expect(usage(DateTime(2026, 12, 23, 23, 20)).resets(now: now, isShort: true), 'Resets 11:20 PM');
    expect(usage(DateTime(2026, 12, 25, 9)).resets(now: now, isShort: true), 'Resets Fri, 9:00 AM');
  });
}

final Json fixtureMac = fixtures.reads.firstWhere((read) => read.route == '/phone/mac').answer!;
