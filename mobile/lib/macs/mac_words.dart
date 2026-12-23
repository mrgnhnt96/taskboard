import '../api/act.dart';
import '../api/mac_error.dart';
import '../connect/mac_link.dart';
import '../connect/reach.dart' as reach;
import '../frame/lost.dart';
import '../frame/times.dart';
import '../models/mac.dart';
import '../needs/back.dart';
import '../store/mac_store.dart';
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

  String get how => switch (Reading.of(this).why) {
    WhyNot.away => 'You’re away from its network',
    WhyNot.noPermission => 'Local Network is off',
    WhyNot.notFound || WhyNot.noAnswer => 'Can’t reach it',
    null => wrong?.words ?? switch (state) {
      Connected() => isThroughTailscale ? 'Connected through Tailscale' : 'Connected on this network',
      _ => 'Looking for it',
    },
  };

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

  /// Said where there's no meter, once little is left.
  String? get hotUsage => switch (usage.where((one) => one.key == 'five_hour').firstOrNull) {
    Usage(:final pct) when pct >= 80 => '${pct.toInt()}% of Claude’s 5-hour limit used',
    _ => null,
  };
}

extension UsageWords on Usage {
  String get title => switch (key) {
    'five_hour' => '5 hours',
    'seven_day' => 'Week',
    _ => label,
  };

  /// `Resets at 11:20 PM`, `Resets Friday at 9:00 AM`.
  String? resets({required DateTime now}) => switch (resetsAt?.toLocal()) {
    final at? when at.isAfter(now) =>
      'Resets ${daysTo(at, from: now) > 0 ? '${weekdayWords(at)} ' : ''}at ${clockWords(at)}',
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

  List<String> get lines => [
    if (hours.on && !hours.open && !isLonger && _goals > 0) _goals == 1 ? '1 goal is finishing' : '$_goals goals are finishing',
    if (hours.on) ?hours.span,
  ];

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
