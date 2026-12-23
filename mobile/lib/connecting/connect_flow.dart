import 'package:flutter/foundation.dart';

import '../api/mac_error.dart';
import '../connect/pair_link.dart';
import '../connect/pair_session.dart';
import '../store/macs.dart';

/// Where connecting a Mac is.
sealed class ConnectStep {
  const ConnectStep();
}

class ToStart extends ConnectStep {
  const ToStart();
}

class ToScan extends ConnectStep {
  const ToScan();
}

class Finding extends ConnectStep {
  const Finding(this.mac);
  final String mac;
}

/// The Mac asks its owner, and both screens show the same digits.
class Confirming extends ConnectStep {
  const Confirming(this.mac, this.check);
  final String mac;
  final String check;
}

class Done extends ConnectStep {
  const Done(this.mac, this.needs);
  final String mac;
  final int needs;
}

enum ConnectWay { scan, again, settings }

/// What went wrong, and what may help.
class Failed extends ConnectStep {
  const Failed(this.title, this.text, this.ways);

  factory Failed.of(PairProblem problem, String mac) => switch (problem) {
    PairProblem(kind: PairTrouble.unreachable, why: WhyNot.noPermission) => const Failed(
      'Local Network is off',
      'Taskboard needs it to find the Mac. In Settings, turn on Local Network for Taskboard.',
      [ConnectWay.settings, ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.unreachable) => Failed(
      'Can’t find $mac',
      'Put this iPhone on the same network as the Mac. Guest and office Wi-Fi can keep devices apart; if this one '
          'does, use another.',
      const [ConnectWay.again, ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.expired) || PairProblem(kind: PairTrouble.refused, code: RefusalCode.badCode) =>
      const Failed('That code has expired', 'Show a new one on the Mac, in Settings, then Phones.', [ConnectWay.scan]),
    PairProblem(kind: PairTrouble.declined) => Failed(
      'Not allowed on $mac',
      'Someone there chose not to let this iPhone in.',
      const [ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.refused, :final text) => Failed(
      '$mac can’t connect',
      text,
      const [ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.checkDiffers) => const Failed(
      'The numbers don’t match',
      'Something on this network may be in between. Connect on a network you trust.',
      [ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.faceCancelled) => const Failed(
      'Face ID was cancelled',
      'It makes the key that only your face unlocks.',
      [ConnectWay.again, ConnectWay.scan],
    ),
    PairProblem(kind: PairTrouble.faceUnavailable) => Failed(
      'Face ID is off',
      'Taskboard needs it to start work on $mac. In Settings, turn on Face ID for Taskboard.',
      const [ConnectWay.settings, ConnectWay.again],
    ),
    PairProblem(kind: PairTrouble.keys) => notSaved,
    PairProblem(kind: PairTrouble.lost) => Failed(
      'Lost connection to $mac',
      'It stopped before the Mac could let this iPhone in.',
      const [ConnectWay.again, ConnectWay.scan],
    ),
  };

  static const notSaved = Failed(
    'Couldn’t save the connection',
    'This iPhone couldn’t make or keep its keys.',
    [ConnectWay.again],
  );

  final String title;
  final String text;

  /// The first is the one to try.
  final List<ConnectWay> ways;
}

/// Connecting a Mac, from what's needed to the Mac being there.
class ConnectFlow extends ChangeNotifier {
  ConnectFlow(this._macs, {required this.phoneName, required this._model, this.lapsed})
    : isAnother = _macs.all.isNotEmpty;

  final Macs _macs;
  final String phoneName;
  final String _model;

  /// There are Macs already, so this can be left at any step.
  final bool isAnother;

  /// The Mac that was connected before and no longer knows this iPhone.
  final String? lapsed;

  /// Why the code in front of the camera is no good.
  String? get scanProblem => _scanProblem;

  String? _scanProblem;
  var _isScanning = false;
  PairLink? _link;
  PairSession? _session;
  var _isOver = false;

  /// The Mac was saved, or couldn't be.
  bool? _isSaved;

  ConnectStep get step {
    final (link, session) = (_link, _session);
    if (link == null || session == null) return _isScanning ? const ToScan() : const ToStart();
    return switch (session.step) {
      PairConnecting() => Finding(link.name),
      PairConfirm(:final check) => Confirming(link.name, check),
      PairFailed(:final problem) => Failed.of(problem, link.name),
      Paired(:final mac) => switch (_isSaved) {
        true => Done(mac.name, mac.needs),
        false => Failed.notSaved,
        null => Finding(link.name),
      },
    };
  }

  void scan() {
    _stop();
    _scanProblem = null;
    _isScanning = true;
    notifyListeners();
  }

  /// Back to where it started, when that's the only way to go.
  void cancel() {
    scan();
    _isScanning = false;
    notifyListeners();
  }

  /// The camera sees the same code many times a second: only the first counts.
  void found(String text) {
    if (_session != null || _isOver) return;
    try {
      _pair(PairLink(text));
    } on PairLinkProblem catch (problem) {
      final words = switch (problem) {
        PairLinkProblem.notALink => 'That isn’t the code from Taskboard on your Mac.',
        PairLinkProblem.newer => 'That code is from a newer Taskboard. Update this app, then scan it again.',
        PairLinkProblem.refused => 'That code doesn’t lead to a Mac on your network.',
      };
      if (_isScanning && words == _scanProblem) return;
      _isScanning = true;
      _scanProblem = words;
      notifyListeners();
    }
  }

  void again() => switch (_link) {
    final link? => _pair(link),
    null => scan(),
  };

  void _pair(PairLink link) {
    _stop();
    _isSaved = null;
    _scanProblem = null;
    _link = link;
    final world = _macs.world;
    final session = _session = PairSession(
      link,
      phoneName: phoneName,
      model: _model,
      keyStore: world.keys,
      wire: world.wire(link.cert),
      surroundings: world.surroundings,
      pace: world.pace,
    )..addListener(notifyListeners);
    notifyListeners();
    _run(session).ignore();
  }

  Future<void> _run(PairSession session) async {
    await session.run();
    final made = session.made;
    if (_session != session || made == null) return;
    try {
      await _macs.add(made.saved, made.keys);
      if (_session == session) _isSaved = true;
    } on MacError {
      if (_session == session) _isSaved = false;
    }
    if (!_isOver) notifyListeners();
  }

  /// Stops asking the Mac. Its question goes away by itself.
  void _stop() {
    _session?.dispose();
    _session = null;
  }

  @override
  void dispose() {
    _isOver = true;
    // It stays on the screen, as it was, while it goes away.
    _session?.dispose();
    super.dispose();
  }
}
