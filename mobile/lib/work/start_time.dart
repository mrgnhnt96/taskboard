import 'package:clock/clock.dart';

import '../frame/times.dart';
import '../needs/back.dart';
import '../store/mac_store.dart';

/// Start times are minutes on the Mac's own clock, wherever the phone is.
extension StartTimes on MacStore {
  DateTime get itsNow => onItsClock(clock.now());

  /// `9:45 PM`, `9:45 PM tomorrow`, `9:45 PM on Thursday`, `9:45 PM on Dec 30`.
  String? startWords(String? minute) => switch (minuteOf(minute)) {
    final at? => startWordsAt(at),
    null => null,
  };

  String startWordsAt(DateTime at) => switch (daysTo(at, from: itsNow)) {
    0 => clockWords(at),
    1 => '${clockWords(at)} tomorrow',
    > 1 && < 7 => '${clockWords(at)} on ${weekdayWords(at)}',
    _ => '${clockWords(at)} on ${dateWords(at)}',
  };

  /// 11:00 PM. Null once that has passed.
  DateTime? get tonight {
    final now = itsNow, at = DateTime(now.year, now.month, now.day, 23);
    return _isAhead(at, now) ? at : null;
  }

  /// When work hours start next, or 8:00 AM.
  ({DateTime at, bool isWorkHours}) get morning {
    final now = itsNow;
    return switch (minuteOf(mac?.hours.nextOpen)) {
      final at? when _isAhead(at, now) => (at: at, isWorkHours: true),
      _ => (at: DateTime(now.year, now.month, now.day + 1, 8), isWorkHours: false),
    };
  }

  DateTime get nextQuarter {
    final now = itsNow;
    return DateTime(now.year, now.month, now.day, now.hour, (now.minute ~/ 15 + 1) * 15);
  }

  bool isAhead(DateTime at) => _isAhead(at, itsNow);

  static bool _isAhead(DateTime at, DateTime now) =>
      at.isAfter(DateTime(now.year, now.month, now.day, now.hour, now.minute));
}

/// As the Mac takes it: `2026-12-21T23:00`.
String minuteText(DateTime at) {
  String two(int number) => '$number'.padLeft(2, '0');
  return '${at.year}-${two(at.month)}-${two(at.day)}T${two(at.hour)}:${two(at.minute)}';
}
