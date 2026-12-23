import 'package:clock/clock.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/api/mac_error.dart';
import 'package:taskboard_phone/connect/mac_link.dart';
import 'package:taskboard_phone/frame/lost.dart';
import 'package:taskboard_phone/frame/times.dart';

/// What the app says when it can't talk to a Mac.
void main() {
  final now = DateTime(2026, 12, 21, 15, 30);

  Reading mac(String name, WhyNot why, {DateTime? heard}) =>
      Reading(id: name, name: name, state: CantReach(why), heard: heard);
  final fine = Reading(id: 'Laptop', name: 'Laptop', state: Looking());

  List<Lost> about(List<Reading> macs, {bool offers = false}) =>
      withClock(Clock.fixed(now), () => Lost.about(macs, offersTailscale: offers));

  test('says nothing while every Mac answers or is being found', () => expect(about([fine]), isEmpty));

  test('says when it was last heard', () {
    final lost = about([mac('Studio', WhyNot.noAnswer, heard: DateTime(2026, 12, 21, 15, 1))]).single;
    expect(lost.words, 'Lost connection to Studio. Last updated ${timeWords(DateTime(2026, 12, 21, 15, 1), now: now)}.');
    expect(lost.words, contains('3:01 PM'));
    expect(lost.way, isA<TryAgain>());
  });

  test('says one line for all that are lost, and names the one that is', () {
    expect(
      about([mac('Studio', WhyNot.noAnswer), mac('Laptop', WhyNot.notFound)]).single.words,
      'Lost connection to both Macs.',
    );
    expect(about([mac('Studio', WhyNot.noAnswer), fine]).single.words, 'Can’t reach Studio.');
  });

  test('offers Tailscale once, and only away from the network', () {
    final away = [mac('Studio', WhyNot.away)];
    expect(about(away, offers: true).single.way, isA<SetUpTailscale>());
    expect(about(away).single.way, isA<TryAgain>());
    expect(about([mac('Studio', WhyNot.noAnswer)], offers: true).single.way, isA<TryAgain>());
  });

  test('leads to Settings when iOS keeps it off the network', () {
    final lost = about([mac('Studio', WhyNot.noPermission), mac('Laptop', WhyNot.away)]).single;
    expect(lost.words, 'Local Network is off for Taskboard, so it can’t find your Macs.');
    expect(lost.way, isA<OpenSettings>());
  });

  test('a Mac that removed this iPhone is connected again', () {
    final lost = about([Reading(id: 'Studio', name: 'Studio', state: Unpaired()), fine]).single;
    expect(lost.words, 'Studio no longer knows this iPhone.');
    expect((lost.way as ConnectAgain).name, 'Studio');
  });

  test('times have 12 hours', () {
    expect(timeWords(DateTime(2026, 12, 21, 0, 5), now: now), contains('12:05 AM'));
    expect(timeWords(DateTime(2026, 12, 20, 13), now: now), contains('1:00 PM'));
  });
}
