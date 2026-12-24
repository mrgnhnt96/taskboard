import 'json.dart';

class GoalLink extends Model {
  GoalLink(super.json) : ref = json['ref']! as String, name = json['name']! as String;

  final String ref;
  final String name;
}

/// More of a text that was cut short.
class MoreText extends Model {
  MoreText(super.json) : text = json['text']! as String, next = json['next'] as int?;

  final String text;
  final int? next;
}

/// What a goal, task or thing that needs the owner lets the phone do.
enum Can {
  answer,
  answerLater,
  pick,
  pickWords,
  pickLater,
  takeBack,
  approve,
  changes,
  done,
  notNeeded,
  cantDo,
  waiting,
  continue_,
  resume,
  tryAgain,
  dismiss,
  approveFix,
  rejectFix,
  run,
  runAt,
  start,
  startAt,
  edit,
  unschedule,
  pause,
  unpause,
  restart,
  stop,
  putOff,
  bringBack,
  drop,
  replan,
  unknown;

  static List<Can> all(Object? json) => [for (final word in textsOf(json)) wordOf(values, word, unknown)];
}
