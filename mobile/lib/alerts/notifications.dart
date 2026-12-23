import 'dart:async';

import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../api/read.dart';
import '../connect/mac_link.dart';
import '../models/mac_event.dart';
import '../store/mac_store.dart';
import '../store/macs.dart';
import '../store/settings.dart';
import '../store/shown.dart';
import 'alert.dart';

/// Notifications from every Mac while the app is open: allowing them, opening what they're about, taking them back, and
/// the badge. An answer from the lock screen never comes here: `ios/Runner/Alerts.swift` sends it.
class Notifications extends ChangeNotifier {
  Notifications(
    this._macs,
    this._settings,
    this._centre, {
    required this._open,
    this._environment = PushEnvironment.current,
  });

  final Macs _macs;
  final Settings _settings;
  final AlertCentre _centre;
  final void Function(Alert) _open;
  final PushEnvironment _environment;

  final _watches = <_Watch>[];
  final _telling = <MacStore>{};
  AlertPermission? _permission;
  String? _token;
  Map<String, int>? _counted;
  var _isAsking = false;
  var _isGone = false;

  /// Null until iOS has said.
  AlertPermission? get permission => _permission;

  /// iOS is asking the owner now.
  bool get isAsking => _isAsking;

  /// Follows the Macs from here on, and opens the notification that opened the app.
  void start() {
    _centre
      ..onTapped = _tapped
      ..onToken = _took;
    _macs.addListener(_changed);
    _changed();
    _tapped();
  }

  // Permission and the token

  /// The owner may have changed it in Settings since.
  Future<void> check() async => _learn(await _centre.permission());

  Future<void> turnOn() async {
    if (_isAsking) return;
    _isAsking = true;
    notifyListeners();
    try {
      _learn(await _centre.ask());
    } finally {
      _isAsking = false;
      if (!_isGone) notifyListeners();
    }
  }

  void _learn(AlertPermission permission) {
    if (_isGone) return;
    // Apple may have given the phone another name since, so it's asked for each time.
    if (permission == AlertPermission.allowed) _centre.register();
    if (permission == _permission) return;
    _permission = permission;
    notifyListeners();
  }

  void _took(String token) {
    _token = token;
    for (final store in _macs.all) {
      unawaited(_tell(store));
    }
  }

  /// Gives a Mac the token when it doesn't have this one yet.
  Future<void> _tell(MacStore store) async {
    final token = _token;
    if (token == null || !store.isConnected) return;
    // Connecting a Mac again makes this a new phone to it.
    final mark = '${store.record.phone.id} ${_environment.name} $token', name = 'push-token-${store.id}';
    if (_settings[name] == mark || !_telling.add(store)) return;
    try {
      await store.perform(Act.push(token, _environment));
      _settings[name] = mark;
    } on MacError {
      // It's told when it's connected again.
    } finally {
      _telling.remove(store);
    }
  }

  // Opening

  Future<void> _tapped() async {
    final alert = await _centre.tapped();
    if (alert != null && !_isGone) _open(alert);
  }

  // Taking back

  Future<void> _takeBack(String key, {required String of}) async {
    final gone = [
      for (final alert in await _centre.delivered())
        if (alert.mac == of && alert.key == key) alert.id,
    ];
    if (gone.isNotEmpty) _centre.remove(gone);
  }

  /// Takes back what no longer waits. iOS doesn't deliver every background push.
  Future<void> _sweep(MacStore store) async {
    // Before the Mac is asked, so one that comes meanwhile stays.
    final shown = [
      for (final alert in await _centre.delivered())
        if (alert.mac == store.id && alert.isInNeeds) alert,
    ];
    if (shown.isEmpty) return;
    final waiting = <String>{};
    String? next;
    try {
      do {
        final page = await store.read(ListRead.needs().page(cursor: next));
        waiting.addAll(page.items.map((item) => item.key));
        next = page.next;
      } while (next != null);
    } on MacError {
      // A list that can't be read takes nothing back.
      return;
    }
    final gone = [
      for (final alert in shown)
        if (!waiting.contains(alert.key)) alert.id,
    ];
    if (gone.isNotEmpty) _centre.remove(gone);
  }

  // Each Mac, and the badge

  void _changed() {
    final all = _macs.all;
    _watches.removeWhere((watch) {
      if (all.contains(watch.mac)) return false;
      watch.dispose();
      return true;
    });
    for (final store in all) {
      if (_watches.any((watch) => identical(watch.mac, store))) continue;
      final watch = _Watch(store, this);
      _watches.add(watch);
      store.show(watch);
    }
    _count();
  }

  /// Nothing is said while a Mac's part isn't known: the badge keeps what it had.
  void _count() {
    if (_macs.needs == null) return;
    final needs = {
      for (final store in _macs.all)
        if (store.state is! Unpaired) store.id: store.mac?.needs ?? 0,
    };
    if (mapEquals(needs, _counted)) return;
    _centre.count(_counted = needs);
  }

  void _connected(MacStore store) {
    // Swift may have changed the badge while the app was in the background.
    _counted = null;
    _count();
    unawaited(_tell(store));
    unawaited(_sweep(store));
  }

  @override
  void dispose() {
    _isGone = true;
    _macs.removeListener(_changed);
    for (final watch in _watches) {
      watch.dispose();
    }
    super.dispose();
  }
}

/// Hears what one Mac says.
class _Watch extends Shown {
  _Watch(this.mac, this._owner) : super(mac);

  final MacStore mac;
  final Notifications _owner;

  @override
  bool get hasContent => true;

  /// There's nothing to read.
  @override
  Future<bool> load() async => true;

  @override
  void take(MacEvent event) {
    if (event case NeedsGone(:final key)) unawaited(_owner._takeBack(key, of: mac.id));
  }

  @override
  void catchUp() {
    if (mac.isConnected && !isGone) _owner._connected(mac);
  }
}
