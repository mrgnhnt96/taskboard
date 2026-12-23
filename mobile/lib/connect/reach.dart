import 'dart:async';

import '../api/mac_error.dart';
import 'pace.dart';
import 'surroundings.dart';
import 'turn.dart';

enum Way { saved, bonjour, away }

/// How a Mac is reached now.
typedef WayIn = ({Way way, Uri url});

/// Where a search ended: a way in, or why there's none. Neither when it was stopped.
typedef Reached = ({WayIn? wayIn, WhyNot? why});

/// Finds a way to a Mac: the saved local address and Bonjour at once, and Tailscale once those had their chance.
class Reach {
  Reach({
    required this.mac,
    required this.cert,
    required this.local,
    required this.away,
    required this.onLocalNetwork,
    required this.surroundings,
    required this.pace,
    required this.answers,
  });

  final String mac;
  final String? cert;
  final Uri? local;
  final Uri? away;
  final bool onLocalNetwork;
  final Surroundings surroundings;
  final Pace pace;

  /// Whether the Mac answers at an address. On the local network that includes its certificate.
  /// The question is dropped when the turn ends.
  final Future<bool> Function(Uri, Turn) answers;

  /// The first to answer wins, even a local address that took longer than Tailscale was held back for.
  Future<Reached> find(Turn outer) async {
    final done = Completer<Reached>();
    final turn = Turn();
    outer.onEnd(turn.end);
    turn.onEnd(() {
      if (!done.isCompleted) done.complete((wayIn: null, why: null));
    });
    var (localTries, denied, awayAsked, awayLeft) = (0, false, false, away != null);

    Future<void> finish(Reached reached) async {
      if (!done.isCompleted) done.complete(reached);
      turn.end();
    }

    Future<void> settle() async {
      if (localTries > 0 || awayLeft || turn.isOver) return;
      final isNear = local == null || await surroundings.isNear(local!);
      await finish((
        wayIn: null,
        why: reason(onLocalNetwork: onLocalNetwork, isNear: isNear, hasAway: away != null, permission: !denied),
      ));
    }

    Future<void> askAway() async {
      if (away == null || awayAsked || turn.isOver) return;
      awayAsked = true;
      if (await answers(away!, turn)) return finish((wayIn: (way: Way.away, url: away!), why: null));
      awayLeft = false;
      await settle();
    }

    Future<void> localFailed() async {
      localTries -= 1;
      if (localTries == 0) unawaited(askAway());
      await settle();
    }

    if (local != null) {
      localTries += 1;
      unawaited(() async {
        if (await answers(local!, turn)) return finish((wayIn: (way: Way.saved, url: local!), why: null));
        await localFailed();
      }());
    }
    if (cert != null) {
      localTries += 1;
      unawaited(() async {
        final (:url, denied: wasDenied) = await _look(cert!, turn);
        if (url != null) return finish((wayIn: (way: Way.bonjour, url: url), why: null));
        denied = denied || wasDenied;
        await localFailed();
      }());
    }
    if (away != null && localTries > 0) unawaited(turn.sleep(pace.localFirst).then((_) => askAway()));
    if (localTries == 0) {
      unawaited(askAway());
      unawaited(settle());
    }
    return done.future;
  }

  Future<({Uri? url, bool denied})> _look(String cert, Turn outer) {
    final done = Completer<({Uri? url, bool denied})>();
    late final StreamSubscription<Look> looking;
    final turn = Turn();
    void finish(Uri? url, {bool denied = false}) {
      if (done.isCompleted) return;
      done.complete((url: url, denied: denied));
      turn.end();
      looking.cancel().ignore();
    }

    looking = surroundings.look(mac: mac, cert: cert).listen((look) async {
      switch (look) {
        case Denied():
          finish(null, denied: true);
        case Found(:final address):
          if (await answers(address, turn)) finish(address);
      }
    });
    outer.onEnd(() => finish(null));
    // Off a local network there's nobody to hear from, except over this phone's own hotspot.
    turn.sleep(onLocalNetwork ? pace.look : pace.localFirst).then((_) => finish(null)).ignore();
    return done.future;
  }

  /// `isNear` is whether the phone is on the network the Mac was last seen on.
  static WhyNot reason({
    required bool onLocalNetwork,
    required bool isNear,
    required bool hasAway,
    required bool permission,
  }) {
    if (!onLocalNetwork && !hasAway) return WhyNot.away;
    if (!permission) return WhyNot.noPermission;
    if (hasAway) return WhyNot.noAnswer;
    return isNear ? WhyNot.notFound : WhyNot.away;
  }
}
