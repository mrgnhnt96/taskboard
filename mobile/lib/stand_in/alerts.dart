import '../alerts/alert.dart';
import '../models/json.dart';
import 'fixtures.dart';

/// Notifications without iOS, which nothing in the app can tap. The owner says yes when asked.
class StandInAlerts implements AlertCentre {
  StandInAlerts({this.allows = AlertPermission.unasked, this._tapped});

  static const token = '5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0de5c0d';

  AlertPermission allows;

  /// What the owner chooses when they're asked.
  AlertPermission choice = AlertPermission.allowed;

  List<Alert> shown = [];
  Alert? _tapped;

  /// Every count the badge was given.
  final counts = <Map<String, int>>[];

  @override
  void Function() onTapped = () {};
  @override
  void Function(String token) onToken = (_) {};

  void tap(Alert alert) {
    _tapped = alert;
    onTapped();
  }

  @override
  Future<AlertPermission> permission() async => allows;
  @override
  Future<AlertPermission> ask() async => allows = choice;
  @override
  void register() => onToken(token);
  @override
  Future<List<Alert>> delivered() async => [...shown];
  @override
  void remove(List<String> ids) => shown.removeWhere((alert) => ids.contains(alert.id));
  @override
  void count(Map<String, int> needs) => counts.add(needs);

  @override
  Future<Alert?> tapped() async {
    final alert = _tapped;
    _tapped = null;
    return alert;
  }

  /// The contract's push about this ref, or of this kind, as in `T12` or `idle`.
  static Alert? push(Fixtures fixtures, String about) {
    for (final push in fixtures.objects('pushes')) {
      final payload = push['payload']! as Json, tb = payload['tb']! as Json;
      if (tb['ref'] != about && tb['what'] != about) continue;
      final words = (payload['aps']! as Json)['alert']! as Json, what = tb['what'];
      return Alert.from({
        'id': '${tb['mac']}.${tb['key']}',
        'title': words['title'],
        'about': words['subtitle'] ?? '',
        'text': words['body'],
        'in_needs': !{'idle', 'goal', 'release'}.contains(what) && !(what == 'plan' && tb['ref'] == null),
        for (final field in ['mac', 'what', 'key', 'ref', 'plan']) field: tb[field],
      });
    }
    return null;
  }
}
