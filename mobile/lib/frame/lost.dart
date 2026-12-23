import 'package:clock/clock.dart';

import '../api/mac_error.dart';
import '../connect/mac_link.dart';
import '../store/mac_store.dart';
import '../theme/palette.dart';
import 'times.dart';

/// What can be done about a lost connection.
sealed class Way {
  const Way();
}

class TryAgain extends Way {
  const TryAgain(this.macs);

  /// The Macs' ids.
  final List<String> macs;
}

/// iOS keeps the app off the local network.
class OpenSettings extends Way {
  const OpenSettings();
}

/// Offered once. After that it's [TryAgain].
class SetUpTailscale extends Way {
  const SetUpTailscale();
}

class ConnectAgain extends Way {
  const ConnectAgain(this.name);
  final String name;
}

/// Only an update helps.
class NoWay extends Way {
  const NoWay();
}

/// What's known of one Mac's connection.
class Reading {
  const Reading({required this.id, required this.name, required this.state, this.reason, this.heard});

  Reading.of(MacStore mac)
    : this(id: mac.id, name: mac.name, state: mac.state, reason: mac.lastReason, heard: mac.record.heard);

  final String id;
  final String name;
  final LinkState state;

  /// Why it was last lost, while it's tried again.
  final WhyNot? reason;
  final DateTime? heard;

  /// Why it can't be reached, also while it's tried again.
  WhyNot? get why => switch (state) {
    CantReach(:final why) => why,
    Looking() => reason,
    _ => null,
  };

  /// Why one thing's buttons are off, on its own page. Null while they work.
  String? get whyNothingCanBeSent => switch (why) {
    WhyNot.away => 'You’re away from $name’s network, so this can’t be sent.',
    WhyNot.noPermission => 'Local Network is off for Taskboard, so it can’t find $name.',
    WhyNot.notFound || WhyNot.noAnswer => 'Can’t reach $name.',
    null => _other?.words,
  };

  /// What's wrong other than that it can't be reached.
  Lost? get _other => switch (state) {
    Unpaired() => Lost('$name no longer knows this iPhone.', tone: Tone.failed, way: ConnectAgain(name)),
    OldApp(:final text) => Lost(text, tone: Tone.failed, way: const NoWay()),
    OldMac(:final text) => Lost(text, tone: Tone.failed, way: TryAgain([id])),
    _ => null,
  };
}

extension Reachable on MacStore {
  /// Nothing can be sent to it now, and it isn't just being found.
  bool get isGone => Reading.of(this).whyNothingCanBeSent != null;
}

/// Macs the app can't talk to now, as the screen says it above what it last read from them.
class Lost {
  const Lost(this.words, {required this.tone, required this.way, this.isTrying = false});

  final String words;
  final Tone tone;
  final Way way;

  /// It's being tried right now.
  final bool isTrying;

  /// One line for all that can't be reached, then one for each Mac that something else is wrong with. `macs` are the
  /// ones the screen shows.
  static List<Lost> about(List<Reading> macs, {required bool offersTailscale}) {
    final gone = [
      for (final mac in macs)
        if (mac.why != null) mac,
    ];
    return [
      if (gone.isNotEmpty) _unreachable(gone, isAll: gone.length == macs.length, offersTailscale: offersTailscale),
      for (final mac in macs) ?mac._other,
    ];
  }

  static Lost _unreachable(List<Reading> gone, {required bool isAll, required bool offersTailscale}) {
    final only = gone.length == 1 ? gone.single.name : null;
    final times = [for (final mac in gone) ?mac.heard]..sort();
    final heard = times.isEmpty ? '' : ' Last updated ${timeWords(times.first, now: clock.now())}.';
    final isTrying = gone.every((mac) => mac.state is Looking);
    final again = TryAgain([for (final mac in gone) mac.id]);
    if (gone.any((mac) => mac.why == WhyNot.noPermission)) {
      return Lost(
        'Local Network is off for Taskboard, so it can’t find ${only ?? 'your Macs'}.$heard',
        tone: Tone.failed,
        way: const OpenSettings(),
      );
    }
    if (isAll && gone.every((mac) => mac.why == WhyNot.away)) {
      return Lost(
        'You’re away from ${only ?? 'your Macs'}’${only == null ? '' : 's'} network, so nothing can be sent.$heard',
        tone: Tone.idle,
        way: offersTailscale ? const SetUpTailscale() : again,
        isTrying: isTrying,
      );
    }
    if (isAll) {
      final whom = only ?? (gone.length == 2 ? 'both Macs' : 'all your Macs');
      return Lost('Lost connection to $whom.$heard', tone: Tone.failed, way: again, isTrying: isTrying);
    }
    final names = _either([for (final mac in gone) mac.name]);
    return Lost('Can’t reach $names.$heard', tone: Tone.idle, way: again, isTrying: isTrying);
  }

  static String _either(List<String> names) => switch (names) {
    [final one] => one,
    [final one, final other] => '$one or $other',
    _ => '${names.take(names.length - 1).join(', ')}, or ${names.last}',
  };
}
