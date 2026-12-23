import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/alerts/alert.dart';
import 'package:taskboard_phone/alerts/notifications.dart';
import 'package:taskboard_phone/frame/lost_banner.dart';
import 'package:taskboard_phone/stand_in/alerts.dart';
import 'package:taskboard_phone/stand_in/mac.dart';
import 'package:taskboard_phone/start/opened.dart';
import 'package:taskboard_phone/store/settings.dart';

import 'app.dart';
import 'support.dart';

void main() {
  Alert push(String about) => StandInAlerts.push(fixtures, about)!;

  group('Every Mac', () {
    /// Follows a Mac that's connected, or will be.
    Future<({StandInAlerts centre, Notifications alerts, List<Alert> opened})> follow(Setup phone) async {
      final centre = StandInAlerts(allows: AlertPermission.allowed), opened = <Alert>[];
      final alerts = Notifications(phone.macs, Settings(phone.world.records), centre, open: opened.add)..start();
      addTearDown(alerts.dispose);
      return (centre: centre, alerts: alerts, opened: opened);
    }

    test('gets the token once, and again when it changed', () async {
      final phone = Setup();
      final (:centre, :alerts, opened: _) = await follow(phone);
      await alerts.check();
      expect(phone.mac.askedFor('POST', '/phone/push'), isEmpty);
      await phone.connect();
      List<Object?> told() => [for (final one in phone.mac.askedFor('POST', '/phone/push')) one.fields['token']];
      await eventually(() => told().length == 1, 'the token');
      expect(phone.mac.askedFor('POST', '/phone/push').single.fields['environment'], 'sandbox');
      await aWhile();
      phone.mac.drop();
      await eventually(() => phone.mac.streams.length == 2 && phone.store.isConnected, 'connecting again');
      await alerts.check();
      await aWhile();
      expect(told(), [StandInAlerts.token]);
      centre.onToken('ab12');
      await eventually(() => told().length == 2, 'the new token');
      expect(told().last, 'ab12');
    });

    test('is told again when it didn’t take the token', () async {
      final phone = Setup()..mac.refuses['/tasks/api/phone/push'] = 'not_found';
      final (centre: _, :alerts, opened: _) = await follow(phone);
      await phone.connect();
      await alerts.check();
      await eventually(() => phone.mac.askedFor('POST', '/phone/push').isNotEmpty, 'the token');
      await aWhile();
      phone.mac.refuses.clear();
      final before = phone.mac.askedFor('POST', '/phone/push').length;
      phone.mac.drop();
      await eventually(() => phone.mac.askedFor('POST', '/phone/push').length > before, 'the token again');
    });

    test('takes back what no longer waits when it’s connected', () async {
      final phone = Setup();
      final (:centre, alerts: _, opened: _) = await follow(phone);
      // One still waits, one was handled meanwhile, and these three never were in Needs me.
      final gone = Alert.from({
        'id': 'gone', 'title': '', 'about': '', 'text': '', 'in_needs': true, //
        'mac': StandInMac.first, 'what': 'question', 'key': 'k_gone',
      });
      final elsewhere = Alert.from({
        'id': 'elsewhere', 'title': '', 'about': '', 'text': '', 'in_needs': true, //
        'mac': StandInMac.second, 'what': 'question', 'key': 'k_gone',
      });
      centre.shown = [push('T12'), gone, elsewhere, push('idle'), push('G2'), push('R9')];
      await phone.connect();
      await eventually(() => centre.shown.length == 5, 'taking it back');
      expect(centre.shown.map((alert) => alert.id), isNot(contains('gone')));
    });

    test('takes nothing back when its list can’t be read', () async {
      final phone = Setup()..mac.refuses['/tasks/api/phone/needs'] = 'not_found';
      final (:centre, alerts: _, opened: _) = await follow(phone);
      centre.shown = [push('T12')];
      await phone.connect();
      await eventually(() => phone.mac.askedFor('GET', '/phone/needs').isNotEmpty, 'asking');
      await aWhile();
      expect(centre.shown, hasLength(1));
    });

    test('takes one back as it’s handled somewhere else', () async {
      final phone = Setup();
      final (:centre, alerts: _, opened: _) = await follow(phone);
      await phone.connect();
      await aWhile();
      centre.shown = [push('T12'), push('T13')];
      phone.mac.say('needs_gone', {'key': push('T12').key, 'how': 'answered', 'at': '2026-12-23T15:00:00Z'});
      await eventually(() => centre.shown.length == 1, 'taking it back');
      expect(centre.shown.single.ref, 'T13');
    });

    test('has its part of the badge, which is said again when it’s back', () async {
      final phone = Setup();
      final (:centre, alerts: _, opened: _) = await follow(phone);
      await phone.connect();
      final needs = phone.store.mac!.needs;
      await eventually(() => centre.counts.isNotEmpty, 'the badge');
      expect(centre.counts.last, {phone.mac.id: needs});
      await aWhile();
      final before = centre.counts.length;
      phone.mac.drop();
      await eventually(() => centre.counts.length > before, 'the badge again');
      expect(centre.counts.last, {phone.mac.id: needs});
    });
  });

  group('Turning them on', () {
    Future<(Opened, StandInAlerts)> connected(WidgetTester tester) async {
      final opened = await tester.open({'new'});
      await tester.shows('Hear when an agent is stuck');
      return (opened, opened.alerts as StandInAlerts);
    }

    testWidgets('is offered with the first Mac', (tester) async {
      final (opened, centre) = await connected(tester);
      expect(tester.id('connected'), findsNothing);
      await tester.tapOn('alerts-on');
      expect(tester.id('page-needs'), findsOne);
      expect(centre.allows, AlertPermission.allowed);
      await tester.until(() => centre.counts.isNotEmpty, 'the badge');
      expect(opened.macs.all.single.isConnected, isTrue);
      await tester.close();
    });

    testWidgets('can wait', (tester) async {
      final (_, centre) = await connected(tester);
      await tester.tapOn('alerts-not-now');
      expect(tester.id('page-needs'), findsOne);
      expect(centre.allows, AlertPermission.unasked);
      await tester.close();
    });

    testWidgets('goes on when iOS is told no', (tester) async {
      final (_, centre) = await connected(tester);
      centre.choice = AlertPermission.refused;
      await tester.tapOn('alerts-on');
      expect(tester.id('page-needs'), findsOne);
      await tester.close();
    });
  });

  group('Tapping one', () {
    testWidgets('that started the app opens the question', (tester) async {
      await tester.open({'tapped-T12'});
      await tester.shows('Which page should it link from?');
      expect(tester.id('page-needs').hitTestable(), findsNothing);
      await tester.tapOn('back');
      expect(tester.id('page-needs'), findsOne);
      await tester.close();
    });

    testWidgets('opens its goal, or its release over Releases', (tester) async {
      final centre = (await tester.open({})).alerts as StandInAlerts;
      await tester.until(() => tester.id('list-needs').evaluate().isNotEmpty);
      centre.tap(push('G2'));
      await tester.until(() => tester.id('page-goal').evaluate().isNotEmpty, 'the goal');
      expect(tester.id('page-goal').hitTestable(), findsOne);
      centre.tap(push('R9'));
      await tester.until(() => tester.id('page-release').evaluate().isNotEmpty, 'the release');
      await tester.tapOn('back');
      expect(tester.id('page-releases'), findsOne);
      await tester.close();
    });

    testWidgets('opens its plan', (tester) async {
      final centre = (await tester.open({})).alerts as StandInAlerts;
      await tester.until(() => tester.id('list-needs').evaluate().isNotEmpty);
      centre.tap(push('G8'));
      await tester.until(() => tester.id('page-plan').hitTestable().evaluate().isNotEmpty, 'the plan');
      await tester.close();
    });

    testWidgets('that says agents are idle lists that Mac’s ready goals', (tester) async {
      final opened = await tester.open({'tapped-idle'});
      await tester.until(() => tester.id('page-ready-goals').evaluate().isNotEmpty, 'the page');
      await tester.until(() => tester.id('mac-${StandInMac.first}').hitTestable().evaluate().isNotEmpty, 'the goals');
      expect(tester.id('mac-${StandInMac.second}').hitTestable(), findsNothing);
      await tester.rest();
      final mac = opened.macs.world.wire(opened.macs[StandInMac.first]!.record.cert) as StandInMac;
      final before = mac.askedFor('GET', '/phone/goals').length;
      await tester.pullDown();
      await tester.until(() => mac.askedFor('GET', '/phone/goals').length > before, 'reading them again');
      await tester.close();
    });

    testWidgets('leaves the tab under it in order', (tester) async {
      await tester.open({'tapped-idle'});
      await tester.until(() => tester.id('page-ready-goals').evaluate().isNotEmpty, 'the page');
      await tester.tapOn('back');
      await tester.until(() => tester.id('goal-G3').hitTestable().evaluate().isNotEmpty, 'the goals');
      await tester.close();
    });

    testWidgets('has its words while the Mac is away', (tester) async {
      await tester.open({'one', 'offline', 'tapped-idle'});
      await tester.shows(push('idle').text);
      expect(find.byType(LostBanner), findsWidgets);
      await tester.close();
    });

    testWidgets('from a Mac that’s gone opens nothing', (tester) async {
      final centre = (await tester.open({'one'})).alerts as StandInAlerts;
      await tester.until(() => tester.id('list-needs').evaluate().isNotEmpty);
      centre.tap(
        Alert.from({
          'id': 'x', 'title': 'Old', 'about': '', 'text': '', 'in_needs': true, //
          'mac': 'mac_gone', 'what': 'question', 'key': 'k',
        }),
      );
      await tester.rest();
      expect(tester.id('page-needs').hitTestable(), findsOne);
      await tester.close();
    });
  });
}
