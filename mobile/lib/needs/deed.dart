import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../compose/attaching.dart' show CannotGo, Stopped;
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'doing.dart';

/// Something that didn't happen, and why.
class Failure {
  const Failure(this.act, this.words, {this.canTryAgain = true});

  final Doing act;
  final String words;

  /// False when asking again could only be answered the same.
  final bool canTryAgain;

  /// Null when the owner knows why.
  static Failure? of(Doing act, MacError error, MacStore mac) {
    if (act.already case final already?) {
      switch (error) {
        case Refused(code: RefusalCode.alreadyHandled):
          return Failure(act, 'Already $already on ${mac.name}.', canTryAgain: false);
        case Refused(code: RefusalCode.conflict, :final text) when text.isNotEmpty:
          return Failure(act, text, canTryAgain: false);
        case Refused(code: RefusalCode.notFound || RefusalCode.notListed):
          return Failure(act, '${act.undone}. It’s no longer on ${mac.name}.', canTryAgain: false);
        case Trouble.pairAgain:
          return Failure(act, '${act.undone}. ${error.why(mac)}', canTryAgain: false);
        case _:
      }
    }
    return switch (error.why(mac)) {
      final why? => Failure(act, '${act.undone}. $why'),
      null => null,
    };
  }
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
  }) => askWith(act, () => action, mac, caught: caught, then: then);

  /// `ready` gets there first what the action names, and makes the action. `stopped` is told when that didn't happen.
  Future<void> askWith<T>(
    Doing act,
    FutureOr<Act<T>> Function() ready,
    MacStore mac, {
    bool Function(MacError)? caught,
    void Function()? stopped,
    required void Function(T) then,
  }) async {
    if (_doing != null) return;
    _doing = act;
    _failure = null;
    _repeat = () => askWith(act, ready, mac, caught: caught, stopped: stopped, then: then);
    _changed();
    try {
      final action = switch (ready()) {
        final Future<Act<T>> later => await later,
        final Act<T> now => now,
      };
      final value = await mac.perform(action);
      _doing = null;
      _repeat = null;
      then(value);
    } on Stopped {
      _doing = null;
      _repeat = null;
      stopped?.call();
    } on CannotGo catch (error) {
      _doing = null;
      _repeat = null;
      _failure = Failure(act, '${act.undone}. ${error.why}', canTryAgain: false);
      Haptic.refused.play();
      stopped?.call();
    } on MacError catch (error) {
      _doing = null;
      if (!(caught?.call(error) ?? false)) {
        _failure = Failure.of(act, error, mac);
        if (_failure != null) Haptic.refused.play();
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
