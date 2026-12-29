import 'json.dart';
import 'shared.dart';

enum NeedsKind { question, design, todo, stage, failed, lost, plan, alert, unknown }

/// Something that waits on the owner.
class NeedsItem extends Row {
  NeedsItem(super.json)
    : key = json['key']! as String,
      kind = wordOf(NeedsKind.values, json['kind']! as String, NeedsKind.unknown),
      at = dateOf(json['at']),
      urgent = json['urgent']! as bool,
      project = json['project'] as String?,
      ref = json['ref'] as String?,
      goal = maybe(json['goal'], GoalLink.new),
      wave = json['wave'] as int?,
      plan = json['plan'] as int?,
      release = json['release'] as String?,
      issue = json['issue'] as String?,
      title = json['title']! as String,
      text = json['text']! as String,
      background = json['background'] as String?,
      gist = maybeTexts(json['gist']) ?? const [],
      holds = json['holds'] as int?,
      changes = json['changes'] as String?,
      steps = maybeTexts(json['steps']),
      finished = maybeTexts(json['finished']),
      next = maybeTexts(json['next']),
      waiting = maybeTexts(json['waiting']),
      ask = maybe(json['ask'], Ask.new),
      can = Can.all(json['can']),
      faceId = Can.all(json['face_id']),
      putOffId = json['put_off_id'] as String?,
      later = maybe(json['later'], Later.new),
      held = maybe(json['held'], Held.new),
      cut = textsOf(json['cut']);

  /// Names this exact question. It changes when what's asked does.
  final String key;
  final NeedsKind kind;
  final DateTime at;
  final bool urgent;
  final String? project;
  final String? ref;
  final GoalLink? goal;
  final int? wave;

  /// The goal plan it's about.
  final int? plan;

  /// The release of [project] whose cut was dropped.
  final String? release;

  /// The backlog item that holds a pull request until its fix is approved or rejected.
  final String? issue;
  final String title;
  final String text;
  final String? background;

  /// What a long background comes down to. Empty for a short one, and until its Mac has it.
  final List<String> gist;

  /// How many tasks can't go on until it's settled. This and the next five are missing from an older Mac's.
  final int? holds;

  /// What a design changes.
  final String? changes;

  /// A to-do's, when it's written as a list. `background` is what came before them.
  final List<String>? steps;

  /// The tasks a review stop comes after, and those that start when it goes on.
  final List<String>? finished;
  final List<String>? next;

  /// The tasks a failed one holds up.
  final List<String>? waiting;
  final Ask? ask;
  final List<Can> can;

  /// Those of `can` that ask for Face ID.
  final List<Can> faceId;
  final String? putOffId;
  final Later? later;
  final Held? held;
  final List<String> cut;

  @override
  String get id => key;
}

class Ask extends Model {
  Ask(super.json) : picker = json['picker']! as bool, questions = listOf(json['questions'], Question.new);

  /// It's a picker in the terminal. An older Mac takes only its own options.
  final bool picker;
  final List<Question> questions;
}

class Question extends Model {
  Question(super.json)
    : question = json['question']! as String,
      header = json['header'] as String?,
      multi = json['multi']! as bool,
      options = listOf(json['options'], Option.new);

  final String question;
  final String? header;
  final bool multi;
  final List<Option> options;
}

class Option extends Model {
  Option(super.json) : label = json['label']! as String, description = json['description'] as String?;

  final String label;
  final String? description;
}

/// Until when it's put off.
class Later extends Model {
  Later(super.json)
    : until = json['until'] as String?,
      afterGoal = json['after_goal'] as String?,
      back = json['back'] as bool?;

  final String? until;
  final String? afterGoal;

  /// Until the owner is back.
  final bool? back;
}

/// The owner's answer, while it waits for work hours to start.
class Held extends Model {
  Held(super.json)
    : said = json['said']! as String,
      until = json['until']! as String,
      answers = switch (json['answers']) {
        final List<Object?> all => [for (final picks in all) [for (final pick in picks! as List<Object?>) pick! as int]],
        _ => null,
      },
      other = switch (json['other']) {
        final List<Object?> all => [for (final words in all) words as String?],
        _ => null,
      },
      files = maybeList(json['files'], ReplyFile.new) ?? const [];

  final String said;

  /// A minute on the Mac's clock.
  final String until;

  /// What was picked for each question of a picker, and the words written beside it.
  final List<List<int>>? answers;
  final List<String?>? other;

  /// The pictures and files that go with it.
  final List<ReplyFile> files;
}

/// A picture or file that a Mac has from a reply. Another reply keeps it by its `id`.
class ReplyFile extends Model {
  ReplyFile(super.json) : id = json['id']! as int, name = json['name']! as String;

  final int id;
  final String name;
}

enum ClosedHow { notNeeded, cantDo, unknown }

/// A to-do the owner closed today without doing it.
class ClosedTodo extends Row {
  ClosedTodo(super.json)
    : ref = json['ref']! as String,
      title = json['title']! as String,
      project = json['project']! as String,
      goal = maybe(json['goal'], GoalLink.new),
      how = wordOf(ClosedHow.values, json['how']! as String, ClosedHow.unknown),
      at = dateOf(json['at']);

  final String ref;
  final String title;
  final String project;
  final GoalLink? goal;
  final ClosedHow how;
  final DateTime at;

  @override
  String get id => ref;
}

/// Something the Mac settled on the owner's behalf.
class Handled extends Row {
  Handled(super.json)
    : id = json['id']! as int,
      at = dateOf(json['at']),
      by = json['by']! as String,
      item = json['item'] as String?,
      verdict = json['verdict'] as String?,
      text = json['text']! as String,
      why = json['why'] as String?,
      ref = json['ref'] as String?,
      title = json['title'] as String?,
      task = json['task'] as String?,
      project = json['project'] as String?,
      goal = json['goal'] as String?,
      canPull = json['can_pull']! as bool;

  @override
  final int id;
  final DateTime at;
  final String by;
  final String? item;
  final String? verdict;
  final String text;
  final String? why;
  final String? ref;
  final String? title;
  final String? task;
  final String? project;
  final String? goal;
  final bool canPull;
}
