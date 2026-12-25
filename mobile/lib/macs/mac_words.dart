import 'package:clock/clock.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../connect/mac_link.dart';
import '../connect/reach.dart' as reach;
import '../frame/lost.dart';
import '../frame/times.dart';
import '../models/mac.dart';
import '../needs/back.dart';
import '../store/mac_store.dart';
import '../store/macs.dart';
import '../theme/glyph.dart';
import '../work/start_time.dart';

/// How a Mac is reached now.
extension HowReached on MacStore {
  /// It answers, but from another network.
  bool get isThroughTailscale => switch (state) {
    Connected(way: reach.Way.away) => true,
    _ => false,
  };

  /// It's only that the phone is somewhere else. Nothing is wrong with the Mac.
  bool get isElsewhere => Reading.of(this).why == WhyNot.away;

  /// `9:12 PM`, when it was last heard from.
  String? get lastHeard => switch (record.heard) {
    final heard? => 'Last updated ${timeWords(heard, now: clock.now())}',
    null => null,
  };

  /// Nothing is known of it yet, and it's being looked for.
  bool get isUnseen => mac == null && !isGone;

  /// What it's doing, where there's room for one thing.
  String get doing {
    if (isGone) return isElsewhere ? 'On another network' : 'Can’t reach it';
    return switch ((state, mac?.running.tasks)) {
      (Connected(), 0) => 'No agents working',
      (Connected(), 1) => '1 agent working',
      (Connected(), final count?) => '$count agents working',
      _ => 'Looking for it',
    };
  }

  /// What's wrong other than that it can't be reached: it doesn't know this phone, or one of the two needs an update.
  Lost? get wrong => Reading.of(this).why != null
      ? null
      : Lost.about([Reading.of(this)], offersTailscale: false).firstOrNull;
}

extension MacWords on Mac {
  /// `4 agents working on 3 goals`.
  String get work {
    if (running.tasks == 0) return 'No agents working';
    final agents = running.tasks == 1 ? '1 agent working' : '${running.tasks} agents working';
    return switch (running.goals) {
      0 => agents,
      1 => '$agents on 1 goal',
      final goals => '$agents on $goals goals',
    };
  }

  /// The first of its two limits with little left: `86% of its 5 hours`.
  String? get hotUsage => [
    for (final (key, words) in const [('five_hour', '5 hours'), ('seven_day', 'week')])
      for (final one in usage)
        if (one.key == key && one.isHot) '${one.pct.toInt()}% of its $words',
  ].firstOrNull;
}

/// The Macs with little left of what Claude allows, on one line. Null when there are none.
String? hotUsage(Macs macs) {
  final hot = [
    for (final mac in macs.all)
      if (mac.isConnected || mac.isGone)
        if (mac.mac?.hotUsage case final words?) (mac, words),
  ];
  return switch (hot) {
    [] => null,
    [(_, final words)] when macs.all.length == 1 => 'Used $words',
    [(final mac, final words)] => '${macs.fullName(mac)} has used $words',
    _ => '${hot.length} Macs are near a Claude limit',
  };
}

extension UsageWords on Usage {
  /// Little of it is left.
  bool get isHot => pct >= 80;

  String get title => switch (key) {
    'five_hour' => '5 hours',
    'seven_day' => 'Week',
    _ => label,
  };

  /// `Resets at 11:20 PM`, `Resets Friday at 9:00 AM`. Short, `Resets 11:20 PM`, `Resets Fri, 9:00 AM`.
  String? resets({required DateTime now, bool isShort = false}) => switch (resetsAt?.toLocal()) {
    final at? when at.isAfter(now) => switch ((weekdayWords(at), clockWords(at))) {
      (_, final time) when daysTo(at, from: now) <= 0 => 'Resets ${isShort ? '' : 'at '}$time',
      (final day, final time) => isShort ? 'Resets ${day.substring(0, 3)}, $time' : 'Resets $day at $time',
    },
    _ => null,
  };
}

/// A Mac's work hours, as its page says them.
class WorkHours {
  WorkHours(Mac mac, {required this.now}) : hours = mac.hours, _goals = mac.running.goals;

  final Hours hours;

  /// On the Mac's clock.
  final DateTime now;
  final int _goals;

  /// Tonight's it can be told to work until.
  static const _nights = ['22:30', '23:30', '23:59'];

  bool get isLonger => hours.on && hours.todayUntil != null;

  String get title {
    if (!hours.on) return 'Always open';
    if (hours.todayUntil case final until?) return 'Working until ${untilWords(until, inWords: true)}';
    if (hours.open) return 'Open now';
    return switch (minuteOf(hours.nextOpen)) {
      final at? => 'Closed until ${nextWords(at, now: now).replaceFirst(RegExp('^at '), '')}',
      null => 'Closed',
    };
  }

  String? get finishing => switch (_goals) {
    _ when !hours.on || hours.open || isLonger => null,
    0 => null,
    1 => '1 goal is finishing',
    final goals => '$goals goals are finishing',
  };

  String? get span => hours.on ? hours.span : null;

  /// Those still ahead. One that has passed would mean tomorrow's.
  List<String> get choices => !hours.on || isLonger
      ? const []
      : [
          for (final night in _nights)
            if (night.compareTo(minuteText(now).split('T').last) > 0) night,
        ];

  /// `10:30 PM` out of `22:30`.
  static String untilWords(String until, {bool inWords = false}) => until == '23:59'
      ? (inWords ? 'midnight' : 'Midnight')
      : switch (DateTime.tryParse('2000-01-01T$until')) {
          final at? => clockWords(at),
          null => until,
        };
}

extension AlertWords on AlertKind {
  String get title => switch (this) {
    AlertKind.question => 'A question',
    AlertKind.approve => 'Something to approve or do',
    AlertKind.broken => 'Something broke',
    AlertKind.idle => 'Nothing is running',
    AlertKind.finished => 'A goal finished',
  };

  Glyph get glyph => switch (this) {
    AlertKind.question => Glyph.question,
    AlertKind.approve => Glyph.design,
    AlertKind.broken => Glyph.stop,
    AlertKind.idle => Glyph.clock,
    AlertKind.finished => Glyph.goals,
  };

  bool isOn(Alerts alerts) => switch (this) {
    AlertKind.question => alerts.question,
    AlertKind.approve => alerts.approve,
    AlertKind.broken => alerts.broken,
    AlertKind.idle => alerts.idle,
    AlertKind.finished => alerts.finished,
  };
}
