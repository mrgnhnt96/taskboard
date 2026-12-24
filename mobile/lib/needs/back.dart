import 'package:clock/clock.dart';
import 'package:timezone/data/latest_10y.dart';
import 'package:timezone/timezone.dart';

import '../api/act.dart';
import '../frame/times.dart';
import '../models/mac.dart';
import '../models/needs.dart' show Later;
import '../store/mac_store.dart';

/// The Mac says its work hours as minutes on its own clock: `2026-12-21T08:00`.
DateTime? minuteOf(String? text) => text == null ? null : DateTime.tryParse(text);

/// `at 8:00 AM`, with the weekday when that isn't today or tomorrow. Both times are on the same clock.
String nextWords(DateTime at, {required DateTime now}) =>
    '${daysTo(at, from: now) > 1 ? '${weekdayWords(at)} ' : ''}at ${clockWords(at)}';

extension HoursWords on Hours {
  /// When work hours start again, while they're over: `at 8:00 AM`.
  String? get next => on && !open
      ? switch (minuteOf(nextOpen)) {
          final at? => nextWords(at, now: clock.now()),
          null => null,
        }
      : null;

  /// When work starts tomorrow, when it's known.
  String? get tomorrow => switch (minuteOf(nextOpen)) {
    final at? when on && daysTo(at, from: clock.now()) == 1 => clockWords(at),
    _ => null,
  };
}

/// The zone a Mac says it's in, as `America/Denver`. Null for one that isn't known.
Location? zoneOf(String? tz) {
  if (tz == null) return null;
  if (!timeZoneDatabase.isInitialized) initializeTimeZones();
  try {
    return getLocation(tz);
  } on Object {
    return null;
  }
}

/// A moment as the clock shows it in that zone.
DateTime onClockOf(String? tz, DateTime at) => switch (zoneOf(tz)) {
  final zone? => TZDateTime.from(at, zone),
  null => at.toLocal(),
};

/// A Mac's own clock, wherever the phone is.
extension MacClock on MacStore {
  /// A moment as that clock shows it.
  DateTime onItsClock(DateTime at) => onClockOf(mac?.tz, at);

  /// The moment when that clock shows `minute`.
  DateTime momentOf(DateTime minute) => switch (zoneOf(mac?.tz)) {
    final zone? => TZDateTime(zone, minute.year, minute.month, minute.day, minute.hour, minute.minute),
    null => minute,
  };
}

extension BackWords on Later {
  /// When something that was put off comes back. `goal` is the name of the one it waits for.
  String line(String? goal) => switch (this) {
    Later(:final afterGoal?) => 'Back when ${goal ?? afterGoal} finishes',
    Later(back: true) => 'Back when you are',
    Later(:final until?) => switch (DateTime.tryParse(until)) {
      final at? => 'Back ${_day(at.toLocal())}',
      null => 'Back later',
    },
    _ => 'Back later',
  };

  static String _day(DateTime at) => switch (daysTo(at, from: clock.now())) {
    <= 0 => 'at ${clockWords(at)}',
    1 => 'tomorrow at ${clockWords(at)}',
    _ => '${dayWords(at)} at ${clockWords(at)}',
  };

  /// The same again, for when bringing it back is undone.
  PutOff get again => switch (this) {
    Later(:final afterGoal?) => PutOff.after(afterGoal),
    Later(back: true) => PutOff.back,
    Later(:final until?) => switch (DateTime.tryParse(until)) {
      final at? => PutOff.minutes((at.difference(clock.now()).inSeconds / 60).ceil().clamp(1, 1 << 31)),
      null => PutOff.tomorrow,
    },
    _ => PutOff.tomorrow,
  };
}
