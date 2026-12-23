/// What came of listening.
sealed class Heard {
  const Heard();
}

/// Everything said since the last `HeardAll`, as it's understood so far.
class HeardWords extends Heard {
  const HeardWords(this.words);

  final String words;
}

/// How loud it is, from 0 to 1.
class HeardLevel extends Heard {
  const HeardLevel(this.level);

  final double level;
}

/// The words so far won't change any more. The next ones start afresh.
class HeardAll extends Heard {
  const HeardAll();
}

/// It stopped by itself.
class HeardEnd extends Heard {
  const HeardEnd();
}

enum ListenTrouble {
  /// The owner doesn't let the app use the microphone, or speech recognition.
  denied,
  unavailable,
}

/// Turns what the owner says into words.
abstract interface class Listener {
  /// Null once it listens, or why it can't.
  Future<ListenTrouble?> start(void Function(Heard) hear);

  /// Forgets what's been said so far, and goes on listening.
  void again();
  void stop();
}
