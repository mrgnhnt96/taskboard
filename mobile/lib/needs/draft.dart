import 'dart:math';

import 'package:flutter/foundation.dart';

import '../compose/attached.dart';
import '../models/needs.dart';

/// What the owner picked and wrote, before it's sent.
@immutable
class Draft {
  const Draft({
    this.picks = const {},
    this.words = const {},
    this.aside = const {},
    this.note = '',
    this.who = '',
    this.attached = const [],
  });

  /// What an answer was put together from. Words that match no option are the owner's own.
  factory Draft.parse(String said, Held? held, List<Question> questions) {
    final picks = <int, Set<int>>{}, words = <int, String>{};
    if (held?.answers case final answers?) {
      return Draft(
        picks: {
          for (final (place, picked) in answers.indexed)
            if (picked.isNotEmpty) place: picked.toSet(),
        },
        words: {for (final (place, own) in (held!.other ?? const <String?>[]).indexed) place: ?own},
      );
    }
    void read(String part, Question? question, int place) {
      final (:picked, :own) = _read(part, question);
      if (picked.isNotEmpty) picks[place] = picked;
      if (own.isNotEmpty) words[place] = own;
    }

    if (questions.length < 2) {
      read(said, questions.firstOrNull, 0);
      return Draft(picks: picks, words: words);
    }
    // Each part is on its own line, after what it's about.
    var rest = said;
    for (final (place, question) in questions.indexed) {
      final start = '${question.about}: ';
      if (!rest.startsWith(start)) return Draft(words: {0: said});
      rest = rest.substring(start.length);
      final end = place + 1 < questions.length ? rest.indexOf('\n${questions[place + 1].about}: ') : -1;
      read(end < 0 ? rest : rest.substring(0, end), question, place);
      rest = end < 0 ? '' : rest.substring(end + 1);
    }
    return Draft(picks: picks, words: words);
  }

  /// The numbers of the options picked, by question.
  final Map<int, Set<int>> picks;

  /// The owner's own words, by question.
  final Map<int, String> words;

  /// The words that made room for a pick, to have back when it's taken back.
  final Map<int, String> aside;

  /// What should change about a design.
  final String note;

  /// Who a to-do waits on.
  final String who;

  /// The pictures and files that go along.
  final List<Attached> attached;

  Draft copyWith({
    Map<int, Set<int>>? picks,
    Map<int, String>? words,
    Map<int, String>? aside,
    String? note,
    String? who,
    List<Attached>? attached,
  }) => Draft(
    picks: picks ?? this.picks,
    words: words ?? this.words,
    aside: aside ?? this.aside,
    note: note ?? this.note,
    who: who ?? this.who,
    attached: attached ?? this.attached,
  );

  static ({Set<int> picked, String own}) _read(String part, Question? question) {
    final options = [...?question?.options.indexed]..sort((one, other) => other.$2.label.length - one.$2.label.length);
    final picked = <int>{};
    var rest = part;
    while (true) {
      final next = options.where((one) => !picked.contains(one.$1) && _leads(one.$2.label, rest)).firstOrNull;
      if (next == null) break;
      picked.add(next.$1);
      rest = rest.substring(next.$2.label.length);
      if (!question!.multi || !rest.startsWith(', ')) break;
      rest = rest.substring(2);
    }
    return rest.isEmpty || rest.startsWith('. ')
        ? (picked: picked, own: rest.substring(min(2, rest.length)))
        : (picked: const {}, own: part);
  }

  /// The label is there whole, not as the start of something longer.
  static bool _leads(String label, String text) {
    if (label.isEmpty || !text.startsWith(label)) return false;
    final rest = text.substring(label.length);
    return rest.isEmpty || rest.startsWith(', ') || rest.startsWith('. ');
  }

  @override
  bool operator ==(Object other) =>
      other is Draft &&
      other.note == note &&
      other.who == who &&
      listEquals([for (final one in other.attached) one.id], [for (final one in attached) one.id]) &&
      mapEquals(other.words, words) &&
      mapEquals(other.aside, aside) &&
      other.picks.length == picks.length &&
      other.picks.entries.every((one) => setEquals(one.value, picks[one.key]));

  @override
  int get hashCode => Object.hash(note, who, picks.length, attached.length, Object.hashAllUnordered(words.values));

  @override
  String toString() => 'Draft($picks, $words, aside: $aside, note: $note, who: $who, attached: ${[for (final one in attached) one.name]})';
}

extension Named on Question {
  /// What its part of an answer is named after.
  String get about => switch (header) {
    final header? when header.isNotEmpty => header,
    _ => question,
  };
}

extension Parts on NeedsItem {
  List<Question> get questions => ask?.questions ?? const [];

  /// What's asked, or what it's about.
  String get headline => kind == NeedsKind.question && questions.length < 2 ? text : title;

  /// The list answers it by itself: one question, one choice.
  List<Option> get quickOptions => switch (questions) {
    [Question(multi: false, :final options)] when kind == NeedsKind.question => options,
    _ => const [],
  };
}
