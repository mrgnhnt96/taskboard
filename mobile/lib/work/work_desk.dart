import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../frame/attached_file.dart';
import '../frame/frame.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';

/// What a goal's, a task's and a backlog item's page have in common: the thing itself, and what's asked of its Mac.
abstract class WorkDesk<T extends Object> extends ChangeNotifier {
  WorkDesk(this.mac, this.frame, this.place, this.ref, this.page) {
    page.addListener(_changed);
    deed.addListener(tell);
    file.addListener(tell);
    mac.addListener(tell);
  }

  final MacStore mac;
  final Frame frame;

  /// The page it's shown on.
  final Place place;
  final String ref;
  final Detail<T> page;
  final deed = Deed();
  final file = AttachedFile();
  String? _state;
  var _isOver = false;

  T? get value => page.value;
  bool get isBusy => deed.doing != null;
  bool get isOver => _isOver;

  /// The Mac doesn't have it any more.
  bool get isGone => switch (page.trouble) {
    Refused(status: 404) => value == null,
    _ => false,
  };

  /// Why there's nothing to show.
  bool get isUnreadable => value == null && !isGone && page.trouble != null;

  /// Its state in words. Once that changes, what couldn't be done to it before no longer matters.
  String? get state;

  void _changed() {
    final state = this.state;
    if (_state != null && state != null && state != _state) {
      if (deed.failure?.canTryAgain ?? false) deed.forget();
    }
    _state = state ?? _state;
    tell();
  }

  Future<void> refresh() => page.refresh();

  /// Asks its Mac for one thing, and reads what became of it.
  Future<void> ask<R>(Doing doing, Act<R> action, {void Function(R)? then}) async {
    await deed.ask(doing, action, mac, then: then ?? (_) => done());
    await _afterwards();
  }

  Future<void> again() async {
    await deed.again();
    await _afterwards();
  }

  void done() {
    Haptic.sent.play();
    if (!_isOver) refresh().ignore();
  }

  /// It may have been dealt with from somewhere else.
  Future<void> _afterwards() async {
    if (deed.failure != null && !_isOver) await refresh();
  }

  void tell() {
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    mac.removeListener(tell);
    deed.dispose();
    file.dispose();
    page.dispose();
    super.dispose();
  }
}
