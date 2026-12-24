import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../frame/frame.dart';
import '../models/releases.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../parts/undo_bar.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'cut.dart';
import 'release_contents.dart';

/// One release, followed from waiting to out.
///
/// It's read from its project's releases, where one that isn't cut yet is too, and by itself when it's older than those.
class ReleaseDesk extends ChangeNotifier {
  ReleaseDesk(this.mac, this.frame, this.place, {this.project, this.ref, this.name}) {
    if (ref case final ref?) _one = mac.release(ref, project: project ?? '')..addListener(_changed);
    if (project case final project?) _follow(project);
    mac.addListener(_macChanged);
    deed.addListener(_tell);
    _changed();
    _settle().ignore();
  }

  final MacStore mac;
  final Frame frame;

  /// The page it's shown on.
  final Place place;

  /// An alert names only the release.
  final String? project;

  /// Null for one that was only just set to be cut. It goes by its name.
  final String? ref;
  final String? name;
  final deed = Deed();
  Detail<Releases>? _all;
  Detail<Release>? _one;
  ReleaseContents? _contents;
  (String, String)? _contentsOf;

  /// It was read, so what isn't there isn't on the Mac.
  var _isSettled = false;
  var _isSettling = false;
  var _isOver = false;

  Cut? get cut =>
      _all?.value?.cut(ref: ref, name: name) ??
      switch (_one?.value) {
        final one? => Cut.one(one),
        null => null,
      };
  ReleaseContents? get contents => _contents;
  bool get isGone => _isSettled && cut == null && mac.isConnected && !_isUnread;
  bool get isUnreadable => _isSettled && cut == null && _isUnread;
  bool get _isUnread =>
      (_all?.isUnreadable ?? true) &&
      switch (_one) {
        final one? => one.isUnreadable && !_isMissing(one),
        null => true,
      };

  static bool _isMissing(Detail<Release> one) => switch (one.trouble) {
    Refused(status: 404) => true,
    _ => false,
  };

  void _follow(String project) => _all = mac.releases(project)..addListener(_changed);

  /// Nothing is read until the Mac is there, so what's missing isn't known to be gone before that.
  Future<void> _settle() async {
    if (_isSettled || _isSettling || _isOver || !mac.isConnected) return;
    _isSettling = true;
    await refresh();
    _isSettling = false;
    _isSettled = mac.isConnected;
    _tell();
  }

  void _macChanged() {
    _settle().ignore();
    _tell();
  }

  void _changed() {
    if (_isOver) return;
    // Its project's events tell when it moves on.
    if (_all == null) {
      if (_one?.value?.project case final project?) _follow(project);
    }
    if (cut case final cut?) {
      final of = (cut.ref ?? 'unreleased', cut.project);
      if (of != _contentsOf) {
        _contentsOf = of;
        _contents?.dispose();
        _contents = ReleaseContents(mac, of: of.$1, project: of.$2);
      }
    }
    _tell();
  }

  void _tell() {
    if (!_isOver) notifyListeners();
  }

  Future<void> refresh() => Future.wait([?_all?.refresh(), ?_one?.refresh(), ?_contents?.refresh()]);

  /// Takes back a cut that waits. It can be set again, as long as there's something left to wait for: without that it
  /// would be cut at once.
  Future<void> cancel() async {
    final cut = this.cut;
    if (cut == null || cut.state != CutState.waiting) return;
    await deed.ask(
      Doing.cancelCut,
      Act.cancelRelease(project: cut.project),
      mac,
      then: (_) {
        Haptic.sent.play();
        frame.close(place);
        final canUndo = cut.after.isNotEmpty && cut.after.every((one) => one.state != 'dead');
        if (!canUndo) return;
        final again = Act.cutRelease(
          cut.name,
          project: cut.project,
          notes: cut.notes,
          after: [for (final one in cut.after) one.ref],
        );
        frame.offer(Undo('${cut.name} won’t be cut', act: () => _cutAgain(frame, mac, cut.name, again).ignore()));
      },
    );
  }

  /// Sets it to be cut again. When the Mac doesn't take it, the same bar says so and offers it once more.
  static Future<void> _cutAgain(Frame frame, MacStore mac, String name, Act<void> again) async {
    try {
      await mac.perform(again);
      Haptic.sent.play();
    } on MacError catch (error) {
      Haptic.refused.play();
      final why = [?error.why(mac)].map((why) => ' $why').join();
      frame.offer(
        Undo(
          '$name still won’t be cut.$why',
          verb: 'Try again',
          act: () => _cutAgain(frame, mac, name, again).ignore(),
        ),
      );
    }
  }

  @override
  void dispose() {
    _isOver = true;
    mac.removeListener(_macChanged);
    _all?.dispose();
    _one?.dispose();
    _contents?.dispose();
    deed.dispose();
    super.dispose();
  }
}
