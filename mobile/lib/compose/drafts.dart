import 'dart:convert';
import 'dart:typed_data';

import '../frame/new_menu.dart';
import '../models/json.dart';
import '../models/later.dart';
import '../models/work.dart';
import '../store/files.dart';
import 'attached.dart';

/// A project on one Mac. Two Macs can have projects of the same name.
typedef Spot = ({String mac, String project});

/// Something new that's been written and not sent.
class Writing {
  const Writing({
    this.words = '',
    this.detail = '',
    this.mac,
    this.project,
    this.runs = false,
    this.plan = PlanKind.auto,
    this.plansFirst = false,
    this.digs = false,
    this.kind = IssueKind.bug,
    this.retries,
    this.hadAttached = 0,
    this.attached = const [],
  });

  factory Writing.of(Json json) => Writing(
    words: json['words'] as String? ?? '',
    detail: json['detail'] as String? ?? '',
    mac: json['mac'] as String?,
    project: json['project'] as String?,
    runs: json['run'] as bool? ?? false,
    plan: PlanKind.values.asNameMap()[json['as']] ?? PlanKind.auto,
    plansFirst: json['plan_first'] as bool? ?? false,
    digs: json['dig'] as bool? ?? false,
    kind: IssueKind.values.asNameMap()[json['kind']] ?? IssueKind.bug,
    retries: json['retries'] as int?,
    hadAttached: json['had_attached'] as int? ?? 0,
    attached: json['attached'] == null ? const [] : listOf(json['attached'], Attached.of),
  );

  /// A prompt's words, or the title of anything else.
  final String words;
  final String detail;
  final String? mac;
  final String? project;

  /// What a prompt is planned into, and whether that runs as soon as it's planned.
  final PlanKind plan;
  final bool runs;

  /// Claude plans a task before it can start.
  final bool plansFirst;

  /// An idea is researched right away.
  final bool digs;
  final IssueKind kind;

  /// The plan that's planned again with these words, on its Mac.
  final int? retries;

  /// How many pictures and files went with that plan.
  final int hadAttached;

  /// The pictures and files that go with it, in the order they came.
  final List<Attached> attached;

  /// Where it goes. Null when it was written before any project was known.
  Spot? get spot => switch ((mac, project)) {
    (final mac?, final project?) => (mac: mac, project: project),
    _ => null,
  };

  bool get hasWords => words.trim().isNotEmpty || detail.trim().isNotEmpty;

  /// The plan it was tried with had the same with it, so that one can be tried again.
  bool get hasSameAttached => attached.length == hadAttached && attached.every((one) => one.there != null);

  /// There's nothing to lose.
  bool get isEmpty => !hasWords && attached.isEmpty;

  Writing copyWith({
    String? words,
    String? detail,
    String? mac,
    String? project,
    bool? runs,
    PlanKind? plan,
    bool? plansFirst,
    bool? digs,
    IssueKind? kind,
    int? Function()? retries,
    List<Attached>? attached,
  }) => Writing(
    words: words ?? this.words,
    detail: detail ?? this.detail,
    mac: mac ?? this.mac,
    project: project ?? this.project,
    runs: runs ?? this.runs,
    plan: plan ?? this.plan,
    plansFirst: plansFirst ?? this.plansFirst,
    digs: digs ?? this.digs,
    kind: kind ?? this.kind,
    retries: retries == null ? this.retries : retries(),
    hadAttached: hadAttached,
    attached: attached ?? this.attached,
  );

  /// These words in the shape of another kind: a prompt is one text, and the others have a title.
  Writing carried(NewThing from, NewThing to) {
    if (to == NewThing.prompt) {
      final kind = from == NewThing.task ? PlanKind.task : null;
      return copyWith(words: mix([words, detail]), detail: '', plan: kind);
    }
    if (from != NewThing.prompt) return this;
    final gap = words.indexOf('\n\n');
    return copyWith(
      words: gap < 0 ? null : words.substring(0, gap),
      detail: gap < 0 ? null : words.substring(gap).trim(),
      plan: PlanKind.auto,
    );
  }

  Writing at(Spot? spot) => spot == null ? this : copyWith(mac: spot.mac, project: spot.project);

  static String mix(List<String> parts) =>
      [for (final part in parts) part.trim()].where((part) => part.isNotEmpty).join('\n\n');

  Json get json => {
    'words': words,
    'detail': detail,
    'mac': ?mac,
    'project': ?project,
    'run': runs,
    'as': plan.name,
    'plan_first': plansFirst,
    'dig': digs,
    'kind': kind.name,
    'retries': ?retries,
    if (hadAttached > 0) 'had_attached': hadAttached,
    if (attached.isNotEmpty) 'attached': [for (final one in attached) one.json],
  };

  @override
  bool operator ==(Object other) => other is Writing && jsonEncode(json) == jsonEncode(other.json);

  @override
  int get hashCode => jsonEncode(json).hashCode;
}

/// One of the things that are being written.
class Draft {
  Draft(this.thing, this._writing) : _isKept = true;

  /// Something that's on its Mac already, so what's changed is only kept there.
  Draft.loose(this.thing, this._writing) : _isKept = false;

  final NewThing thing;
  final bool _isKept;
  Writing _writing;

  Writing get writing => _writing;
}

/// Keeps what's written until it's sent, each in its own project, and the answers to an idea's questions.
class Drafts {
  Drafts(this._files);

  final Files _files;
  ({List<Draft> all, List<Spot> used, IssueKind kind})? _kept;
  Map<String, String>? _answers;

  static const _file = 'new.json';

  /// What a draft is of, as it's kept. A prompt was only for a goal once.
  static final _things = {...NewThing.values.asNameMap(), 'goal': NewThing.prompt};

  /// The files of the version that kept one draft of each kind, whatever its project.
  static const _oldFiles = {
    NewThing.task: 'task.json',
    NewThing.prompt: 'goal.json',
    NewThing.idea: 'idea.json',
    NewThing.backlog: 'issue.json',
  };

  /// The last one written comes first.
  List<Draft> get all => List.unmodifiable(_load()?.all ?? const []);

  /// Where new things went, the last one first.
  List<Spot> get used => List.unmodifiable(_load()?.used ?? const []);

  /// What was written for a project, or last of all without one. One that has no project yet is for any.
  Draft? find(NewThing thing, Spot? spot) {
    final ofKind = all.where((one) => one.thing == thing);
    if (spot == null) return ofKind.firstOrNull;
    return ofKind.where((one) => one.writing.spot == spot).firstOrNull ??
        ofKind.where((one) => one.writing.spot == null).firstOrNull;
  }

  /// What was written for a project, or an empty one to begin with.
  Draft at(NewThing thing, Spot? spot) {
    final draft = find(thing, spot) ?? Draft(thing, Writing(kind: _load()?.kind ?? IssueKind.bug));
    return draft.._writing = draft.writing.at(spot);
  }

  /// A draft with nothing in it isn't kept.
  void keep(Draft draft, Writing writing) {
    if (draft._writing == writing) return;
    draft._writing = writing;
    if (!draft._isKept) return;
    final kept = _load();
    if (kept == null) return;
    final (:all, :used, :kind) = kept;
    all.remove(draft);
    if (!writing.isEmpty) all.insert(0, draft);
    _save((all: all, used: used, kind: draft.thing == NewThing.backlog ? writing.kind : kind));
  }

  void drop(Draft draft) {
    if (_load() case final kept? when kept.all.remove(draft)) _save(kept);
  }

  /// The bytes of one that's attached. Null when they're gone, or while the phone is locked.
  Uint8List? read(Attached one) => _files.read(one.file);

  String pathOf(Attached one) => _files.path(one.file);

  /// Forgets these, but for those that something still has.
  void forget(Iterable<Attached> all) {
    if (all.isEmpty) return;
    final used = _used();
    if (used == null) return;
    for (final one in all) {
      if (one.there == null && !used.contains(one.file)) _files.delete(one.file);
    }
  }

  /// What else has pictures and files that are still wanted, as a reply that's being written.
  final others = <Iterable<Attached> Function()>[];

  /// Forgets the pictures and files that nothing has any more.
  void sweep() {
    final used = _used();
    if (used == null) return;
    _files.names(Attached.folder).where((name) => !used.contains(name)).forEach(_files.delete);
  }

  /// Null while the phone is locked.
  Set<String>? _used() => switch (_load()) {
    final kept? => {
      for (final all in [for (final draft in kept.all) draft.writing.attached, for (final other in others) other()])
        for (final one in all)
          if (one.there == null) one.file,
    },
    null => null,
  };

  /// Something new went there.
  void use(Spot spot) {
    if (_load() case final kept?) {
      kept.used
        ..remove(spot)
        ..insert(0, spot);
      _save(kept);
    }
  }

  /// Null while the phone is locked: it's asked again next time.
  ({List<Draft> all, List<Spot> used, IssueKind kind})? _load() {
    if (_kept case final kept?) return kept;
    final (json, isLocked) = _read(_file);
    if (isLocked) return null;
    if (json == null) return _loadOld();
    return _kept = (
      all: [
        for (final one in json['drafts'] as List? ?? const [])
          if (one case {'thing': final String thing})
            if (_things[thing] case final thing?) Draft(thing, Writing.of(one as Json)),
      ],
      used: [
        for (final one in json['used'] as List? ?? const [])
          if (one case {'mac': final String mac, 'project': final String project}) (mac: mac, project: project),
      ],
      kind: IssueKind.values.asNameMap()[json['kind']] ?? IssueKind.bug,
    );
  }

  ({List<Draft> all, List<Spot> used, IssueKind kind})? _loadOld() {
    final old = <NewThing, Writing>{};
    for (final MapEntry(key: thing, value: name) in _oldFiles.entries) {
      final (json, isLocked) = _read(name);
      if (isLocked) return null;
      if (json != null) old[thing] = Writing.of(json);
    }
    final kept = _kept = (
      all: [
        for (final MapEntry(key: thing, value: writing) in old.entries)
          if (writing.hasWords) Draft(thing, writing),
      ],
      used: {for (final writing in old.values) ?writing.spot}.toList(),
      kind: old[NewThing.backlog]?.kind ?? IssueKind.bug,
    );
    if (old.isNotEmpty) {
      _save(kept);
      if (_files.has(_file)) _oldFiles.values.forEach(_files.delete);
    }
    return kept;
  }

  void _save(({List<Draft> all, List<Spot> used, IssueKind kind}) kept) {
    _kept = kept;
    final json = {
      'drafts': [for (final one in kept.all) {'thing': one.thing.name, ...one.writing.json}],
      'used': [for (final (:mac, :project) in kept.used) {'mac': mac, 'project': project}],
      // The next backlog item starts with it.
      'kind': kept.kind.name,
    };
    _files.write(_file, utf8.encode(jsonEncode(json)));
  }

  String answer(String mac, String idea, int round, String question) =>
      _allAnswers['$mac $idea $round $question'] ?? '';

  void setAnswer(String mac, String idea, int round, String question, String words) {
    final all = _allAnswers, key = '$mac $idea $round $question';
    if ((all[key] ?? '') == words) return;
    words.isEmpty ? all.remove(key) : all[key] = words;
    _writeAnswers();
  }

  bool hasAnswer(String mac, String idea) =>
      _allAnswers.entries.any((one) => one.key.startsWith('$mac $idea ') && one.value.trim().isNotEmpty);

  void dropAnswers(String mac, String idea) {
    final before = _allAnswers.length;
    _allAnswers.removeWhere((key, _) => key.startsWith('$mac $idea '));
    if (_allAnswers.length != before) _writeAnswers();
  }

  static const _answersFile = 'answers.json';

  Map<String, String> get _allAnswers {
    if (_answers case final answers?) return answers;
    final (json, isLocked) = _read(_answersFile);
    if (isLocked) return {};
    return _answers = {
      for (final MapEntry(:key, :value) in (json ?? const <String, Object?>{}).entries)
        if (value is String) key: value,
    };
  }

  void _writeAnswers() {
    if (_answers case final answers?) _files.write(_answersFile, utf8.encode(jsonEncode(answers)));
  }

  /// What's in a file, and whether there is one that can't be read now.
  (Json?, bool) _read(String name) {
    final data = _files.read(name);
    if (data == null) return (null, _files.has(name));
    try {
      return (jsonDecode(utf8.decode(data)) as Json, false);
    } on Object {
      return (null, false);
    }
  }
}

/// The start of what somebody wrote, in quotes.
String quoted(String words) {
  final line = words.trim().replaceAll(RegExp(r'\s+'), ' ');
  return '“${line.length > 40 ? '${line.substring(0, 39).trimRight()}…' : line}”';
}
