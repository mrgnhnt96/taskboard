import '../models/json.dart';

/// Whether iOS lets the app show notifications.
enum AlertPermission { unasked, allowed, refused }

/// A notification that's shown, or was tapped, with the words that came with it.
class Alert {
  Alert.from(Json told)
    : id = told['id']! as String,
      title = told['title']! as String,
      about = told['about']! as String,
      text = told['text']! as String,
      mac = told['mac']! as String,
      what = told['what']! as String,
      key = told['key']! as String,
      isInNeeds = told['in_needs']! as bool,
      ref = told['ref'] as String?,
      plan = told['plan'] as int?;

  /// iOS's name for it.
  final String id;
  final String title;
  final String about;
  final String text;
  final String mac;

  /// What it's about, as in `question`, `goal` or `idle`.
  final String what;
  final String key;

  /// It's about something in Needs me, so it goes once that no longer waits.
  final bool isInNeeds;
  final String? ref;
  final int? plan;
}

/// The phone's notifications.
abstract interface class AlertCentre {
  /// Told when one is tapped. [tapped] then has it.
  set onTapped(void Function() onTapped);

  /// Told Apple's name for this phone, some time after [register], and again when it changes.
  set onToken(void Function(String token) onToken);

  Future<AlertPermission> permission();

  /// Lets iOS ask the owner, and answers with what they chose.
  Future<AlertPermission> ask();
  void register();

  /// Those that are shown now.
  Future<List<Alert>> delivered();
  void remove(List<String> ids);

  /// How much waits on each Mac, by its id. The badge is all of it.
  void count(Map<String, int> needs);

  /// The one that was tapped last, once.
  Future<Alert?> tapped();
}
