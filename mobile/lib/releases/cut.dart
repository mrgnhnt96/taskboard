import '../frame/times.dart';
import '../models/releases.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';

/// How far a release is. What the owner should look at first comes first.
enum CutState {
  failed('Failed', Glyph.stop, Tone.failed),
  building('Building', Glyph.releases, Tone.working),
  waiting('Waiting', Glyph.clock, Tone.idle),
  out('Out', Glyph.tick, Tone.done),

  /// It was cut, and the board can't see its build.
  made('Cut', Glyph.releases, Tone.idle);

  const CutState(this.words, this.glyph, this.tone);

  final String words;
  final Glyph glyph;
  final Tone tone;
}

/// One release, however far it is.
class Cut {
  const Cut({
    required this.project,
    required this.name,
    required this.state,
    this.notes,
    this.at,
    this.why,
    this.after = const [],
    this.ref,
    this.runUrl,
    this.pageUrl,
    this.log = const [],
    this.logLines = 0,
  });

  Cut.made(MadeRelease made)
    : this(
        project: made.project,
        name: made.name,
        notes: made.notes,
        state: switch (made) {
          MadeRelease(failedAt: _?) => CutState.failed,
          MadeRelease(shipped: true) => CutState.out,
          MadeRelease(shipped: false) || MadeRelease(runLooking: true) => CutState.building,
          _ => CutState.made,
        },
        at: made.failedAt ?? made.cutAt,
        why: made.failedReason,
        ref: made.ref,
        runUrl: made.runUrl,
        pageUrl: made.pageUrl,
      );

  Cut.one(Release release)
    : this(
        project: release.project,
        name: release.name ?? release.ref,
        notes: release.notes,
        state: switch (release.state) {
          ReleaseState.building => CutState.building,
          ReleaseState.failed => CutState.failed,
          ReleaseState.out => CutState.out,
          ReleaseState.unreleased || ReleaseState.unknown => CutState.made,
        },
        at: release.state == ReleaseState.failed ? release.failedAt : release.cutAt,
        why: release.failedReason,
        ref: release.ref,
        runUrl: release.runUrl,
        pageUrl: release.pageUrl,
      );

  Cut.pending(PendingRelease pending)
    : this(
        project: pending.project,
        name: pending.name,
        notes: pending.notes,
        state: pending.running == true || pending.now == true ? CutState.building : CutState.waiting,
        at: pending.runningAt,
        after: pending.after,
        log: pending.log ?? const [],
        logLines: pending.logLines ?? pending.log?.length ?? 0,
      );

  Cut.dropped(DroppedRelease dropped, {required String project})
    : this(project: project, name: dropped.name, state: CutState.failed, at: dropped.at, why: dropped.why);

  final String project;
  final String name;
  final String? notes;
  final CutState state;

  /// When it failed, else when it was cut.
  final DateTime? at;

  /// Why it failed.
  final String? why;

  /// What it waits for.
  final List<ReleaseWaitsFor> after;

  /// Null while the Mac has only set it to be cut.
  final String? ref;
  final String? runUrl;
  final String? pageUrl;

  /// The last lines its script said, out of [logLines].
  final List<String> log;
  final int logLines;

  /// Its project is busy with it, or it needs another try.
  bool get isInProgress => switch (state) {
    CutState.waiting || CutState.building || CutState.failed => true,
    CutState.out || CutState.made => false,
  };

  /// What it's up to: `Building, 4 min`, `Waiting for Checkout`, `Failed at 9:12 PM`.
  String words({required DateTime now}) => switch (state) {
    CutState.waiting => 'Waiting for $_waitsFor',
    CutState.building => at == null ? 'Building' : 'Building, ${spanWords(at!, now: now)}',
    CutState.out => _dated(' since ', now),
    CutState.failed || CutState.made => _dated(' ', now),
  };

  /// The first goal it waits for by name, and how many more.
  String get _waitsFor => switch ([for (final one in after) if (one.state != 'met') one]) {
    [] => 'the board',
    [final one] => one.title ?? one.ref,
    [final one, ...final rest] => '${one.title ?? one.ref} and ${rest.length} more',
  };

  String _dated(String joint, DateTime now) => switch (at) {
    final at? => '${state.words}${daysTo(at.toLocal(), from: now.toLocal()) == 0 ? ' at ' : joint}${pastWords(at, now: now)}',
    null => state.words,
  };
}

/// A release, and the Mac that cuts it.
typedef CutOn = ({MacStore mac, Cut cut});

extension Standing on Releases {
  /// What's being cut, waits, or didn't come out. A project has one at a time.
  Cut? get current {
    if (pending case final pending?) return Cut.pending(pending);
    if (dropped case final dropped?) return Cut.dropped(dropped, project: project ?? '');
    return switch (_made.firstOrNull) {
      final first? when first.isInProgress => first,
      _ => null,
    };
  }

  Iterable<Cut> get _made => (releases ?? const []).map(Cut.made);

  /// All but the one that's in progress.
  List<Cut> get earlier {
    final now = current?.ref;
    return [
      for (final one in _made)
        if (one.ref != now) one,
    ];
  }

  /// The newest that came out.
  Cut? get last => _made.where((one) => !one.isInProgress).firstOrNull;

  /// The one a page is about. One that was just set to be cut has no ref yet, and goes by its name until it does.
  Cut? cut({String? ref, String? name}) {
    if (ref != null) return _made.where((one) => one.ref == ref).firstOrNull;
    if (current case final now? when now.name == name) return now;
    return _made.where((one) => one.name == name).firstOrNull;
  }

  /// What the next one is likely called. One that failed is likely cut again under its own name.
  String get nextName => switch (current) {
    Cut(state: CutState.failed, :final name) => name,
    _ => nameAfter(releases?.firstOrNull?.name ?? ''),
  };
}

final _lastNumber = RegExp(r'^(.*?)(\d+)(\D*)$', dotAll: true);

/// The name with its last number one higher, and nothing for one without a number.
String nameAfter(String name) {
  final match = _lastNumber.firstMatch(name);
  final number = match == null ? null : int.tryParse(match[2]!);
  if (match == null || number == null) return '';
  final width = match[2]!.startsWith('0') ? match[2]!.length : 0;
  return '${match[1]}${'${number + 1}'.padLeft(width, '0')}${match[3]}';
}

/// `just now`, `4 min`, `2 h 5 min`.
String spanWords(DateTime since, {required DateTime now}) => switch (now.difference(since).inMinutes) {
  < 1 => 'just now',
  final minutes when minutes < 60 => '$minutes min',
  final minutes when minutes % 60 == 0 => '${minutes ~/ 60} h',
  final minutes => '${minutes ~/ 60} h ${minutes % 60} min',
};

/// The time when it's today, else the day: `9:12 PM`, `yesterday`, `Friday`, `Dec 4`, `Dec 4, 2025`.
String pastWords(DateTime date, {required DateTime now}) {
  final at = date.toLocal(), today = now.toLocal();
  return switch (daysTo(today, from: at)) {
    0 => clockWords(at),
    1 => 'yesterday',
    >= 2 && <= 6 => weekdayWords(at),
    _ when at.year == today.year => dateWords(at),
    _ => '${dateWords(at)}, ${at.year}',
  };
}

String changesWords(int count) => count == 1 ? '1 change' : '$count changes';
