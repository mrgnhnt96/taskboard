import 'dart:convert';

import '../frame/new_menu.dart';
import '../models/json.dart';
import '../models/later.dart';
import '../store/files.dart';

/// Something new that's been written and not sent. The files are the ones the app has always kept.
class Writing {
  const Writing({
    this.words = '',
    this.detail = '',
    this.mac,
    this.project,
    this.runs = false,
    this.digs = false,
    this.kind = IssueKind.bug,
    this.retries,
  });

  factory Writing.of(Json json) => Writing(
    words: json['words'] as String? ?? '',
    detail: json['detail'] as String? ?? '',
    mac: json['mac'] as String?,
    project: json['project'] as String?,
    runs: json['run'] as bool? ?? false,
    digs: json['dig'] as bool? ?? false,
    kind: IssueKind.values.asNameMap()[json['kind']] ?? IssueKind.bug,
    retries: json['retries'] as int?,
  );

  /// A goal's words, or the title of anything else.
  final String words;
  final String detail;
  final String? mac;
  final String? project;

  /// A goal runs as soon as it's planned.
  final bool runs;

  /// An idea is researched right away.
  final bool digs;
  final IssueKind kind;

  /// The plan that's planned again with these words, on its Mac.
  final int? retries;

  bool get hasWords => words.trim().isNotEmpty || detail.trim().isNotEmpty;

  Writing copyWith({
    String? words,
    String? detail,
    String? mac,
    String? project,
    bool? runs,
    bool? digs,
    IssueKind? kind,
    int? Function()? retries,
  }) => Writing(
    words: words ?? this.words,
    detail: detail ?? this.detail,
    mac: mac ?? this.mac,
    project: project ?? this.project,
    runs: runs ?? this.runs,
    digs: digs ?? this.digs,
    kind: kind ?? this.kind,
    retries: retries == null ? this.retries : retries(),
  );

  /// Without what was written. Where it goes and what kind it is stay for the next one.
  Writing get cleared => Writing(mac: mac, project: project, kind: kind);

  /// These words in the shape of another kind: a goal is one text, and the others have a title.
  Writing carried(NewThing from, NewThing to) {
    if (to == NewThing.goal) return copyWith(words: mix([words, detail]), detail: '');
    if (from != NewThing.goal) return this;
    final gap = words.indexOf('\n\n');
    return gap < 0 ? this : copyWith(words: words.substring(0, gap), detail: words.substring(gap).trim());
  }

  static String mix(List<String> parts) =>
      [for (final part in parts) part.trim()].where((part) => part.isNotEmpty).join('\n\n');

  Json get json => {
    'words': words,
    'detail': detail,
    'mac': ?mac,
    'project': ?project,
    'run': runs,
    'dig': digs,
    'kind': kind.name,
    'retries': ?retries,
  };

  @override
  bool operator ==(Object other) => other is Writing && jsonEncode(json) == jsonEncode(other.json);

  @override
  int get hashCode => jsonEncode(json).hashCode;
}

/// Keeps what's written until it's sent, one of each kind, and the answers to an idea's questions.
class Drafts {
  Drafts(this._files);

  final Files _files;
  final _writings = <NewThing, Writing>{};
  Map<String, String>? _answers;

  Writing operator [](NewThing thing) =>
      _writings[thing] ??
      switch (_read(_fileOf(thing))) {
        (final json?, _) => _writings[thing] = Writing.of(json),
        // It can't be read while the phone is locked: ask again next time.
        (null, true) => const Writing(),
        (null, false) => _writings[thing] = const Writing(),
      };

  void operator []=(NewThing thing, Writing writing) {
    if (_writings[thing] == writing) return;
    _writings[thing] = writing;
    _files.write(_fileOf(thing), utf8.encode(jsonEncode(writing.json)));
  }

  /// Where the last thing went, for a kind that hasn't gone anywhere yet.
  ({String mac, String project})? get place {
    for (final thing in NewThing.values) {
      if (this[thing] case Writing(:final mac?, :final project?)) return (mac: mac, project: project);
    }
    return null;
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

  static String _fileOf(NewThing thing) => '${thing == NewThing.backlog ? 'issue' : thing.name}.json';
}

/// The start of what somebody wrote, in quotes.
String quoted(String words) {
  final line = words.trim().replaceAll(RegExp(r'\s+'), ' ');
  return '“${line.length > 40 ? '${line.substring(0, 39).trimRight()}…' : line}”';
}
