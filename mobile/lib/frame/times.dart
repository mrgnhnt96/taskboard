const _months = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/// `7:12 PM`, with the day before it when that isn't today: `Dec 21, 7:12 PM`.
String timeWords(DateTime date, {required DateTime now}) {
  final at = date.toLocal(), today = now.toLocal();
  final hour = at.hour % 12 == 0 ? 12 : at.hour % 12;
  final time = '$hour:${'${at.minute}'.padLeft(2, '0')} ${at.hour < 12 ? 'AM' : 'PM'}';
  final isToday = at.year == today.year && at.month == today.month && at.day == today.day;
  return isToday ? time : '${_months[at.month - 1]} ${at.day}, $time';
}
