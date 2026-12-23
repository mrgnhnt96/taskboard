import 'dart:async';

import 'package:flutter/foundation.dart';

import '../models/work.dart';
import '../store/contents.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import 'goal_standing.dart';

/// The tasks of a goal whose name has some words. Without words it's all of them.
class GoalFind extends ChangeNotifier {
  GoalFind(this.mac, this.ref) {
    _list = _read('');
  }

  static const pause = Duration(milliseconds: 250);

  final MacStore mac;
  final String ref;
  late Listing<TaskRow> _list;

  /// What the rows are for. The rows stay until the next ones are there.
  var _words = '';
  Listing<TaskRow>? _next;
  Timer? _timer;

  String get words => _words;
  Listing<TaskRow> get list => _list;

  /// The words the owner typed so far.
  void find(String typed) {
    final words = typed.trim();
    _timer?.cancel();
    if (words.isEmpty) return _ask('');
    _timer = Timer(pause, () => _ask(words));
  }

  void _ask(String words) {
    _next?.dispose();
    _next = null;
    if (words == _words) return;
    late final Listing<TaskRow> next;
    void took() {
      if (_next != next || !next.isLoaded && !next.isUnreadable) return;
      _next = null;
      _list.dispose();
      _list = next;
      _words = words;
      next.removeListener(took);
      next.addListener(notifyListeners);
      notifyListeners();
    }

    next = _next = mac.tasks(goal: ref, words: words.isEmpty ? null : words)..addListener(took);
    took();
  }

  Future<void> refresh() => _list.refresh();

  Listing<TaskRow> _read(String words) =>
      mac.tasks(goal: ref, words: words.isEmpty ? null : words)..addListener(notifyListeners);

  /// `22 of 42 tasks`. Null until it's known.
  String? heading(int total) => switch (_list) {
    Listing(isLoaded: false) => null,
    _ when _words.isEmpty => tasksWords(total),
    Listing(total: final found) => '$found of ${tasksWords(total)}',
  };

  @override
  void dispose() {
    _timer?.cancel();
    _next?.dispose();
    _list.dispose();
    super.dispose();
  }
}
