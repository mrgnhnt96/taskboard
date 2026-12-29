import 'dart:async';
import 'dart:math';

import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/read.dart';
import '../compose/attached.dart';
import '../compose/drafts.dart' show Drafts;
import '../compose/picker.dart';
import '../frame/together.dart';
import '../models/json.dart';
import '../models/needs.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../store/settings.dart';
import 'closed_list.dart';
import 'draft.dart';
import 'handled_list.dart';
import 'held.dart';
import 'matter.dart';

/// Everything that waits on the owner, from every shown Mac: the list, what was put off, and what goes out later.
class NeedsDesk extends ChangeNotifier {
  NeedsDesk(
    this._settings, {
    required this.drafts,
    required this.picker,
    this._pause = const Duration(milliseconds: 1100),
  }) : _answers = _saved(_settings) {
    drafts.others.add(_attached);
    for (final one in <Listenable>[items, later, _holding, closed, handled]) {
      one.addListener(_changed);
    }
    _watchHeld();
  }

  static const _held = 'held-answers';

  final Settings _settings;

  /// Where the pictures and files of the replies are until they're sent.
  final Drafts drafts;
  final Picker picker;

  /// Told when something was dealt with here, other than closed, which can be undone.
  void Function()? didAct;

  /// How long something that ended still says how, in its old place.
  final Duration _pause;

  late final items = Together<NeedsItem>((mac) => mac.needs(), comesFirst: _comesFirst, onRead: _learn);

  /// Each Mac's soonest back is first.
  late final later = Together<NeedsItem>(
    (mac) => mac.needs(later: true),
    comesFirst: (one, other) => (one.later?.until ?? '9').compareTo(other.later?.until ?? '9') < 0,
    onRead: _learn,
  );
  late final _holding = Together<NeedsItem>((mac) => mac.held(), comesFirst: (_, _) => true, onRead: _holds);
  final closed = ClosedList();
  final handled = HandledList();

  final _matters = <String, Matter>{};
  var _leaving = <({Matter matter, int place})>[];
  final _timers = <Timer>{};
  List<HeldAnswer> _answers;
  Timer? _goingOut;
  List<Matter>? _rows;

  /// What the list showed last, to know where something was when it ends.
  var _order = <String>[];
  var _isOver = false;

  /// Urgent first, then what has waited longest.
  static bool _comesFirst(NeedsItem one, NeedsItem other) =>
      one.urgent == other.urgent ? one.at.isBefore(other.at) : one.urgent;

  void _changed() {
    _rows = null;
    if (!_isOver) notifyListeners();
  }

  /// The one model of an item, wherever it's shown.
  Matter matter(MacStore mac, NeedsItem item) {
    final id = '${mac.id} ${item.id}';
    final old = _matters[id];
    if (old != null && identical(old.mac, mac)) return old;
    // The Mac was connected again. What was typed is still the owner's.
    old?.removeListener(_changed);
    final matter = Matter(
      this,
      mac,
      item,
      draft: old?.draft ?? const Draft(),
      held: heldAnswer(id),
    );
    return _matters[id] = matter..addListener(_changed);
  }

  Iterable<Attached> _attached() => _matters.values.expand((matter) => matter.wanted);

  Matter? known(String mac, String key) => _matters['$mac $key'];

  /// A matter may be older than its Mac's list, as the copy the app starts with.
  void _learn(MacStore mac, List<NeedsItem> items) {
    for (final item in items) {
      known(mac.id, item.key)?.learn(item);
    }
  }

  void follow(List<MacStore> macs) {
    items.follow(macs);
    later.follow(macs);
    _holding.follow([
      for (final mac in macs)
        if (mac.listsHeld) mac,
    ]);
    closed.follow(macs);
    handled.follow(macs);
    _rows = null;
  }

  Future<void> refresh() =>
      Future.wait([items.refresh(), later.refresh(), _holding.refresh(), closed.refresh(), handled.refresh()]);

  /// Looks one up on its Mac, among the put off and the answered ones too. Null when it doesn't wait any more.
  Future<NeedsItem?> find(String key, MacStore mac) async {
    for (final list in [ListRead.needs(), ListRead.needs(later: true), if (mac.listsHeld) ListRead.held]) {
      String? cursor;
      do {
        final page = await mac.read(list.page(cursor: cursor));
        if (page.items.where((item) => item.key == key).firstOrNull case final item?) return item;
        cursor = page.next;
      } while (cursor != null);
    }
    return null;
  }

  // The list

  /// Most urgent first.
  List<Matter> get rows => _rows ??= _listed();

  List<Matter> _listed() {
    final rows = [
      for (final one in items.rows)
        if (matter(one.mac, one.item) case final waits when waits.isWaiting) waits,
    ];
    // What was just brought back takes its place at once, before its Mac lists it again.
    for (final one in later.rows) {
      final back = matter(one.mac, one.item);
      if (!back.isWaiting || rows.contains(back)) continue;
      final place = rows.indexWhere((row) => _comesFirst(back.item, row.item));
      rows.insert(place < 0 ? rows.length : place, back);
    }
    for (final (:matter, :place) in _leaving) {
      if (!rows.contains(matter)) rows.insert(min(place, rows.length), matter);
    }
    _order = [for (final row in rows) row.id];
    return rows;
  }

  /// What's still to be dealt with, after this one.
  Matter? next({required Matter after}) =>
      rows.where((one) => !identical(one, after) && one.outcome == null).firstOrNull;

  List<Matter> get putOff => [
    for (final one in later.rows)
      if (matter(one.mac, one.item) case final waits when waits.isPutOff && waits.outcome == null) waits,
  ];

  /// Closes one again that was opened from the closed ones.
  Future<void> closeAgain(ClosedTodo item, MacStore mac) async {
    NeedsItem? open() => items.rows
        .where((one) => identical(one.mac, mac) && one.item.kind == NeedsKind.todo && one.item.ref == item.ref)
        .firstOrNull
        ?.item;
    // The Mac may not have listed it yet.
    if (open() == null) await items.refresh();
    if (open() case final open?) await matter(mac, open).close(item.how);
  }

  void ended(Matter matter) {
    if (!(matter.outcome?.isElsewhere ?? true)) didAct?.call();
    final place = _order.indexOf(matter.id);
    if (place < 0) return;
    _leaving = [..._leaving, (matter: matter, place: place)]..sort((one, other) => one.place - other.place);
    late final Timer timer;
    timer = Timer(_pause, () {
      _timers.remove(timer);
      _leaving = [
        for (final one in _leaving)
          if (!identical(one.matter, matter)) one,
      ];
      _changed();
    });
    _timers.add(timer);
    _rows = null;
  }

  /// It ended, and events since were missed: if it's listed again, it starts over.
  void forget(Matter matter) {
    if (!identical(_matters[matter.id], matter)) return;
    _matters.remove(matter.id);
    matter.leave();
    _rows = null;
  }

  // Going out later

  /// The answers that wait for work hours, the soonest first.
  List<HeldAnswer> held(List<MacStore> macs) {
    final ids = {for (final mac in macs) mac.id};
    return [
      for (final one in _answers)
        if (ids.contains(one.mac) && one.ends.isAfter(clock.now())) one,
    ]..sort((one, other) => one.ends.compareTo(other.ends));
  }

  HeldAnswer? heldAnswer(String id) =>
      _answers.where((one) => one.id == id && one.ends.isAfter(clock.now())).firstOrNull;

  /// The question of a held answer, which its Mac lists nowhere else.
  NeedsItem? heldItem(String key, MacStore mac) =>
      held([mac]).where((one) => one.item.key == key).firstOrNull?.item;

  /// A Mac listed the answers it holds, and what this phone remembers is no more than those.
  void _holds(MacStore mac, List<NeedsItem> items) {
    final listed = [for (final item in items) ?HeldAnswer.listed(mac, item)];
    _keep([
      for (final one in _answers)
        if (one.mac != mac.id) one,
      ...listed,
    ]);
    for (final answer in listed) {
      _matters[answer.id]?.learnHeld(answer.item, answer);
    }
    final ids = {for (final one in listed) one.id};
    for (final matter in [..._matters.values]) {
      if (identical(matter.mac, mac) && !ids.contains(matter.id)) unawaited(matter.isNotHeld());
    }
  }

  void hold(HeldAnswer answer) => _keep([
    for (final one in _answers)
      if (one.id != answer.id) one,
    answer,
  ]);

  void release(String id) {
    if (_answers.any((one) => one.id == id)) {
      _keep([
        for (final one in _answers)
          if (one.id != id) one,
      ]);
    }
  }

  void _keep(List<HeldAnswer> answers) {
    _answers = answers;
    _settings[_held] = [for (final one in answers) one.json];
    _watchHeld();
    _changed();
  }

  /// Stops showing each once it went out.
  void _watchHeld() {
    _goingOut?.cancel();
    if (_answers.isEmpty || _isOver) return;
    final next = _answers.map((one) => one.ends).reduce((one, other) => one.isBefore(other) ? one : other);
    final wait = next.difference(clock.now());
    _goingOut = Timer(wait.isNegative ? Duration.zero : wait, () {
      _keep([
        for (final one in _answers)
          if (one.ends.isAfter(clock.now())) one,
      ]);
    });
  }

  static List<HeldAnswer> _saved(Settings settings) {
    try {
      return [for (final one in settings[_held]! as List<Object?>) HeldAnswer.from(one! as Json)];
    } on Object {
      // Nothing was saved, or an older version of the app did.
      return const [];
    }
  }

  @override
  void dispose() {
    _isOver = true;
    drafts.others.remove(_attached);
    _goingOut?.cancel();
    for (final timer in _timers) {
      timer.cancel();
    }
    for (final matter in _matters.values) {
      matter.dispose();
    }
    items.dispose();
    later.dispose();
    _holding.dispose();
    closed.dispose();
    handled.dispose();
    super.dispose();
  }
}
