/// How long the app waits for things. Tests are quicker.
class Pace {
  const Pace({
    this.localFirst = const Duration(seconds: 2),
    this.look = const Duration(seconds: 6),
    this.answer = const Duration(seconds: 8),
    this.retries = const [
      Duration(seconds: 1),
      Duration(seconds: 2),
      Duration(seconds: 4),
      Duration(seconds: 8),
      Duration(seconds: 16),
      Duration(seconds: 30),
    ],
    this.silence = const Duration(seconds: 45),
    this.pairing = const Duration(seconds: 30),
    this.reread = const Duration(seconds: 1),
  });

  /// How long the local network has before Tailscale is tried too.
  final Duration localFirst;

  /// How long a look over Bonjour goes on when nothing is found.
  final Duration look;

  /// How long an address may take to answer.
  final Duration answer;

  /// After losing the stream: the wait before each try, the last one repeated.
  final List<Duration> retries;

  /// The stream says something every 20 seconds. After this much silence it's lost.
  final Duration silence;

  /// How long pairing keeps trying to connect, the owner's answer to iOS's network question included.
  final Duration pairing;

  /// The least time between two reads of the same page.
  final Duration reread;
}
