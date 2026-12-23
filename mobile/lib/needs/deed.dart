import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'doing.dart';

/// Something that didn't happen, and why.
class Failure {
  const Failure(this.act, this._why);

  final Doing act;
  final String _why;

  String get words => '${act.undone}. $_why';
}

/// One thing at a time that's asked of a Mac, and what to say when it didn't happen.
class Deed extends ChangeNotifier {
  Doing? _doing;
  Failure? _failure;
  Future<void> Function()? _repeat;
  var _isOver = false;

  Doing? get doing => _doing;
  Failure? get failure => _failure;

  /// Doing it again sends the same action, so the Mac can't do it twice. `caught` tells whether an error was dealt with.
  Future<void> ask<T>(
    Doing act,
    Act<T> action,
    MacStore mac, {
    bool Function(MacError)? caught,
    required void Function(T) then,
  }) async {
    if (_doing != null) return;
    _doing = act;
    _failure = null;
    _repeat = () => ask(act, action, mac, caught: caught, then: then);
    _changed();
    try {
      final value = await mac.perform(action);
      _doing = null;
      _repeat = null;
      then(value);
    } on MacError catch (error) {
      _doing = null;
      if (!(caught?.call(error) ?? false)) {
        if (error.why(mac) case final why?) {
          _failure = Failure(act, why);
          Haptic.refused.play();
        }
      }
    }
    _changed();
  }

  Future<void> again() async => await _repeat?.call();

  void forget() {
    if (_failure == null && _repeat == null) return;
    _failure = null;
    _repeat = null;
    _changed();
  }

  void _changed() {
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    super.dispose();
  }
}
