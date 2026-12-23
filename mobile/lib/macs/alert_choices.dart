import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../models/mac.dart';
import '../needs/doing.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'mac_words.dart';

/// Which alerts one Mac sends to this phone. A switch moves at once, and moves back when the Mac doesn't take it.
class AlertChoices extends ChangeNotifier {
  AlertChoices(this.mac) : _me = mac.me() {
    _me.addListener(notifyListeners);
  }

  final MacStore mac;
  final Detail<Me> _me;

  /// What was switched and isn't read back yet.
  final _asked = <AlertKind, bool>{};
  final _turns = <AlertKind, int>{};
  ({AlertKind kind, bool isOn, String why})? _failed;
  var _isOver = false;

  ({AlertKind kind, bool isOn, String why})? get failed => _failed;

  /// Null until the Mac was ever asked.
  bool? isOn(AlertKind kind) => _asked[kind] ?? switch (_me.value) {
    final me? => kind.isOn(me.alerts),
    null => null,
  };

  bool get isKnown => _me.value != null;
  bool get isUnreadable => _me.isUnreadable;

  /// Why none arrive, whatever is chosen.
  String? get trouble => switch (_me.value?.push) {
    Push(state: PushState.off || PushState.refused, :final why) => why ?? '${mac.name} can’t send alerts to this iPhone.',
    _ => null,
  };

  Future<void> refresh() => _me.refresh();

  Future<void> set(AlertKind kind, bool isOn) async {
    final turn = _turns[kind] = (_turns[kind] ?? 0) + 1;
    _asked[kind] = isOn;
    _failed = null;
    notifyListeners();
    try {
      await mac.perform(Act.alerts({kind: isOn}));
      if (!_isOver) await _me.refresh();
    } on MacError catch (error) {
      if (_isOver || _turns[kind] != turn) return;
      if (error.why(mac) case final why?) {
        _failed = (kind: kind, isOn: isOn, why: '“${kind.title}” is still ${isOn ? 'off' : 'on'}. $why');
        Haptic.refused.play();
      }
    }
    // A later switch is still on its way.
    if (_isOver || _turns[kind] != turn) return;
    _asked.remove(kind);
    notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    _me
      ..removeListener(notifyListeners)
      ..dispose();
    super.dispose();
  }
}
