import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/mac_error.dart';
import '../api/read.dart';
import '../models/work.dart';
import '../store/mac_store.dart';
import '../store/settings.dart';

/// What's searched for. The kind that was looked at comes first.
enum SearchGroup {
  goal('Goals', 'goals'),
  task('Tasks', 'tasks'),
  issue('Backlog', 'backlog'),
  idea('Ideas', 'ideas');

  const SearchGroup(this.title, this.id);

  final String title;

  /// As in `backlog`, for `search-backlog`.
  final String id;

  static List<SearchGroup> from(SearchGroup? first) => [?first, ...values.where((group) => group != first)];
}

/// Something that matches, on one Mac.
class Found {
  const Found(this.mac, this.group, this.hit);

  final MacStore mac;
  final SearchGroup group;
  final Hit hit;

  /// What's still open is more likely what's meant.
  bool get isOpen =>
      !const {'done', 'archived', 'drop', 'defer', 'fixed', 'task', 'ticket', 'dropped', 'shelved'}.contains(hit.state);

  static int _bestFirst(Found one, Found other) {
    if (one.isOpen != other.isOpen) return one.isOpen ? -1 : 1;
    final score = other.hit.score.compareTo(one.hit.score);
    return score != 0 ? score : other.hit.id.compareTo(one.hit.id);
  }
}

/// Looks for words on every shown Mac at once.
class Searching extends ChangeNotifier {
  Searching(this._settings);

  static const pause = Duration(milliseconds: 250);

  /// As many of a kind as one Mac is asked for.
  static const most = 100;
  static const _key = 'recent-searches', _kept = 6;

  final Settings _settings;
  List<MacStore> _macs = const [];
  Timer? _timer;
  var _typed = '';
  var _asked = 0;
  var _isGone = false;

  /// What the results are of. They stay until the next ones are there. Null before any.
  String? words;
  Map<SearchGroup, List<Found>> found = const {};
  var isLooking = false;

  /// The Macs that couldn't be asked, by name.
  List<String> silent = const [];

  bool get isEmpty => found.values.every((list) => list.isEmpty);

  /// None of the Macs could say.
  bool get isUnknown => words != null && silent.length >= _macs.length;

  List<String> get recent => switch (_settings[_key]) {
    final List all => [...all.whereType<String>()],
    _ => const [],
  };

  /// On these. It looks again when they aren't the same as before.
  void follow(List<MacStore> macs) {
    if (listEquals(macs, _macs)) return;
    _macs = macs;
    _look(wait: false);
  }

  void find(String typed) {
    final words = typed.trim();
    if (words == _typed) return;
    _typed = words;
    _look();
  }

  Future<void> again() => _ask();

  void _look({bool wait = true}) {
    _timer?.cancel();
    _asked++;
    // One letter is in nearly everything.
    if (_typed.length < 2) {
      words = null;
      found = const {};
      silent = const [];
      isLooking = false;
      return _tell();
    }
    isLooking = true;
    _tell();
    if (!wait) return unawaited(_ask());
    _timer = Timer(pause, _ask);
  }

  Future<void> _ask() async {
    if (_typed.length < 2) return;
    final asked = ++_asked, words = _typed, macs = _macs;
    final all = {for (final group in SearchGroup.values) group: <Found>[]}, silent = <String>{};
    var isTooShort = false;
    await Future.wait([
      for (final mac in macs)
        for (final group in SearchGroup.values)
          () async {
            try {
              final hits = await mac.read(Read.search(words, kind: group.name, limit: most));
              all[group]!.addAll([for (final hit in hits.hits) Found(mac, group, hit)]);
            } on Refused catch (refusal) {
              // The Mac finds no word in it to look for.
              if (refusal.status == 400) {
                isTooShort = true;
              } else {
                silent.add(mac.name);
              }
            } on MacError {
              silent.add(mac.name);
            }
          }(),
    ]);
    if (_isGone || asked != _asked) return;
    isLooking = false;
    for (final list in all.values) {
      list.sort(Found._bestFirst);
    }
    found = all;
    this.silent = [...silent]..sort();
    this.words = isTooShort && isEmpty && silent.isEmpty ? null : words;
    _tell();
  }

  /// Kept once a result was opened: then the words were the right ones.
  void keep() {
    final words = this.words;
    if (words == null) return;
    _settings[_key] = [
      words,
      ...recent.where((one) => one.toLowerCase() != words.toLowerCase()),
    ].take(_kept).toList();
  }

  void _tell() {
    if (!_isGone) notifyListeners();
  }

  @override
  void dispose() {
    _isGone = true;
    _timer?.cancel();
    super.dispose();
  }
}
