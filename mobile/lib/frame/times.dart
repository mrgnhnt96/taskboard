const _months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const _weekdays = ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'];

/// `7:12 PM`, with the day before it when that isn't today: `Dec 21, 7:12 PM`.
String timeWords(DateTime date, {required DateTime now}) {
  final at = date.toLocal(), today = now.toLocal();
  return daysTo(at, from: today) == 0 ? clockWords(at) : '${_months[at.month - 1]} ${at.day}, ${clockWords(at)}';
}

/// `8:00 AM`, on whichever clock the date is.
String clockWords(DateTime at) {
  final hour = at.hour % 12 == 0 ? 12 : at.hour % 12;
  return '$hour:${'${at.minute}'.padLeft(2, '0')} ${at.hour < 12 ? 'AM' : 'PM'}';
}

/// `Monday`.
String weekdayWords(DateTime day) => _weekdays[day.weekday - 1];

/// `Monday, Dec 28`.
String dayWords(DateTime day) => '${weekdayWords(day)}, ${_months[day.month - 1]} ${day.day}';

/// `Dec 28`.
String dateWords(DateTime day) => '${_months[day.month - 1]} ${day.day}';

/// How many midnights there are between two times on the same clock.
int daysTo(DateTime at, {required DateTime from}) =>
    DateTime.utc(at.year, at.month, at.day).difference(DateTime.utc(from.year, from.month, from.day)).inDays;

/// How long ago it was: `now`, `5m`, `2h`, `3d`.
String ageWords(DateTime since, {required DateTime now}) => switch (now.difference(since)) {
  Duration(:final inDays) when inDays > 0 => '${inDays}d',
  Duration(:final inHours) when inHours > 0 => '${inHours}h',
  Duration(:final inMinutes) when inMinutes > 0 => '${inMinutes}m',
  _ => 'now',
};

/// How long something went on: `24m`, `3h`, `2d`. Never less than a minute.
String lengthWords(DateTime since, {required DateTime now}) => switch (ageWords(since, now: now)) {
  'now' => '1m',
  final words => words,
};

/// `just now`, `24m ago`.
String agoWords(DateTime since, {required DateTime now}) => switch (ageWords(since, now: now)) {
  'now' => 'just now',
  final words => '$words ago',
};

/// `just now`, `4 min`, `2 h 5 min`.
String spanWords(DateTime since, {required DateTime now}) => switch (now.difference(since).inMinutes) {
  < 1 => 'just now',
  final minutes when minutes < 60 => '$minutes min',
  final minutes when minutes % 60 == 0 => '${minutes ~/ 60} h',
  final minutes => '${minutes ~/ 60} h ${minutes % 60} min',
};
