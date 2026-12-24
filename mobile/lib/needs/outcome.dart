import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../frame/times.dart';
import '../parts/goal_thread.dart';
import '../theme/palette.dart';

/// What became of something that waited on the owner.
@immutable
class Outcome {
  const Outcome._(this.words, this.tone, this.segment, {this.isElsewhere = false, this.isHeld = false});

  const Outcome.running(String? hint) : this._(hint ?? 'Running', Tone.working, Segment.running);

  /// The answer waits for work hours. `time` is `at 8:00 AM`.
  const Outcome.scheduled(String time) : this._('Goes out $time', Tone.idle, Segment.waiting, isHeld: true);
  const Outcome.waiting(String who) : this._('Waiting on $who', Tone.idle, Segment.waiting);

  /// Settled on the Mac, or by the Mac.
  factory Outcome.elsewhere(String? how, {required String mac, required DateTime at}) {
    var words = (how ?? 'It doesn’t need you now.').replaceAll('on the Mac', 'on $mac').replaceAll("'", '’');
    if (words.endsWith('.')) words = words.substring(0, words.length - 1);
    if (words.startsWith('Answered') || words.startsWith('Dealt with')) {
      words = '$words at ${timeWords(at, now: clock.now())}';
    }
    return Outcome._(words, Tone.idle, Segment.running, isElsewhere: true);
  }

  static const sent = Outcome._('Sent', Tone.working, Segment.running);
  static const approved = Outcome._('Approved', Tone.done, Segment.done);
  static const sentBack = Outcome._('Sent back with your note', Tone.working, Segment.running);
  static const done = Outcome._('Done', Tone.done, Segment.done);
  static const notNeeded = Outcome._('Not needed', Tone.done, Segment.done);
  static const dismissed = Outcome._('Dismissed', Tone.done, Segment.done);
  static const rejected = Outcome._('Back in the backlog', Tone.done, Segment.done);
  static const continued = Outcome._('Running again', Tone.working, Segment.running);
  static const tryingAgain = Outcome._('Trying again', Tone.working, Segment.running);
  static const skipped = Outcome._('Carrying on without it', Tone.working, Segment.running);
  static const restarted = Outcome._('Restarted', Tone.working, Segment.running);

  final String words;
  final Tone tone;

  /// What its own part of the goal's thread turns into.
  final Segment segment;
  final bool isElsewhere;

  /// It can still be changed, until it goes out.
  final bool isHeld;

  @override
  bool operator ==(Object other) => other is Outcome && other.words == words && other.isElsewhere == isElsewhere;

  @override
  int get hashCode => words.hashCode;

  @override
  String toString() => words;
}
