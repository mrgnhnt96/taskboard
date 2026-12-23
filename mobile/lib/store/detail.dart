import '../api/mac_error.dart';
import '../api/read.dart';
import '../models/mac_event.dart';
import 'shown.dart';

/// One thing's own page. It opens with what was last shown, then with what the Mac says now, and is read again when an
/// event names the thing.
class Detail<T extends Object> extends Shown {
  Detail(super.store, this._read, {required this._isNamed}) {
    if (store.saved.read(_read.target) case final body?) {
      try {
        _value = _read.value(body);
      } on MacError {
        // An older version of the app may have saved it.
      }
    }
    store.show(this);
  }

  final Read<T> _read;
  final bool Function(MacEvent) _isNamed;
  T? _value;

  T? get value => _value;

  @override
  bool get hasContent => _value != null;

  @override
  void take(MacEvent event) {
    if (event is! Reset && !_isNamed(event)) return;
    want();
    catchUp();
  }

  @override
  Future<bool> load() async {
    try {
      final body = (await store.send(_read.call)).body;
      _value = _read.value(body);
      failed(null);
      store.saved.write(_read.target, body);
      return true;
    } on MacError catch (error) {
      failed(error);
      if (error case Refused(status: 404)) {
        _value = null;
        store.saved.delete(_read.target);
      }
      return Shown.isFinal(error);
    } finally {
      changed();
    }
  }
}
