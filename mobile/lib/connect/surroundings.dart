/// What looking for a Mac on the local network came across.
sealed class Look {
  const Look();
}

class Found extends Look {
  const Found(this.address);

  final Uri address;
}

/// iOS doesn't let the app look on the local network.
class Denied extends Look {
  const Denied();
}

/// The network around the phone. Tests and the stand-in Mac have one of their own.
abstract interface class Surroundings {
  /// Whether the phone is on a local network: now, and again each time the network changes.
  Stream<bool> changes();

  /// Looks for one Mac over Bonjour until it's no longer listened to. The first look makes iOS ask for permission.
  Stream<Look> look({required String mac, required String cert});

  /// Whether an address is on a network the phone is on. True when there's no telling.
  Future<bool> isNear(Uri address);
}
