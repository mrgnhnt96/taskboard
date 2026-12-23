import 'json.dart';
import 'shared.dart';

enum IdeaState { new_, digging, reported, planned, shelved, dropped, unknown }

class IdeaRow extends Row {
  IdeaRow(super.json)
    : ref = json['ref']! as String,
      title = json['title']! as String,
      project = json['project']! as String,
      state = wordOf(IdeaState.values, json['state']! as String, IdeaState.unknown),
      planning = json['planning']! as bool,
      questions = json['questions']! as int,
      goal = json['goal'] as String?,
      updatedAt = dateOf(json['updated_at']),
      researchingSince = maybeDate(json['researching_since']);

  final String ref;
  final String title;
  final String project;
  final IdeaState state;
  final bool planning;
  final int questions;
  final String? goal;
  final DateTime updatedAt;

  /// When the research that's going on began. Older Macs don't say.
  final DateTime? researchingSince;

  @override
  String get id => ref;
}

class Idea extends IdeaRow {
  Idea(super.json)
    : detail = json['detail'] as String?,
      report = maybe(json['report'], IdeaRound.new),
      error = json['error'] as String?,
      cut = textsOf(json['cut']);

  final String? detail;
  final IdeaRound? report;
  final String? error;
  final List<String> cut;
}

/// One look into an idea, and what it found.
class IdeaRound extends Model {
  IdeaRound(super.json)
    : id = json['id']! as int,
      focus = json['focus'] as String?,
      report = maybe(json['report'], IdeaReport.new),
      sha = json['sha'] as String?,
      web = json['web']! as bool,
      startedAt = dateOf(json['started_at']),
      finishedAt = maybeDate(json['finished_at']),
      error = json['error'] as String?,
      source = json['source'] as String?,
      behind = json['behind'] as int?,
      stale = json['stale']! as bool,
      stopped = json['stopped']! as bool,
      answers = maybe(json['answers'], (all) => {for (final MapEntry(:key, :value) in all.entries) key: value! as String});

  final int id;
  final String? focus;
  final IdeaReport? report;
  final String? sha;
  final bool web;
  final DateTime startedAt;
  final DateTime? finishedAt;
  final String? error;
  final String? source;
  final int? behind;
  final bool stale;
  final bool stopped;

  /// A question's id to what the owner said.
  final Map<String, String>? answers;
}

class IdeaReport extends Model {
  IdeaReport(super.json)
    : verdict = json['verdict'] as String?,
      why = json['why'] as String?,
      blocks = maybeList(json['blocks'], IdeaBlock.from);

  final String? verdict;
  final String? why;

  /// Old reports have none.
  final List<IdeaBlock>? blocks;
}

/// A piece of a report. One this app doesn't know, or can't read, is an [UnknownBlock]: skip it.
sealed class IdeaBlock extends Model {
  const IdeaBlock(super.json);

  static IdeaBlock from(Json json) {
    try {
      return switch (json['type']) {
        'gist' => GistBlock(json),
        'scorecard' => ScorecardBlock(json),
        'points' => PointsBlock(json),
        'question' => QuestionBlock(json),
        'compare' => CompareBlock(json),
        'flow' => FlowBlock(json),
        'code' => CodeBlock(json),
        'related' => RelatedBlock(json),
        _ => UnknownBlock(json),
      };
    } on TypeError {
      return UnknownBlock(json);
    }
  }
}

class GistBlock extends IdeaBlock {
  GistBlock(super.json) : text = json['text']! as String;

  final String text;
}

class ScorecardBlock extends IdeaBlock {
  ScorecardBlock(super.json)
    : fit = json['fit'] as String?,
      size = json['size'] as String?,
      risk = json['risk'] as String?;

  final String? fit;
  final String? size;
  final String? risk;
}

class PointsBlock extends IdeaBlock {
  PointsBlock(super.json) : title = json['title'] as String?, items = listOf(json['items'], Point.new);

  final String? title;
  final List<Point> items;
}

class Point extends Model {
  Point(super.json)
    : short = json['short']! as String,
      detail = json['detail'] as String?,
      tag = json['tag'] as String?;

  final String short;
  final String? detail;
  final String? tag;
}

class QuestionBlock extends IdeaBlock {
  QuestionBlock(super.json)
    : id = json['id']! as String,
      text = json['text']! as String,
      choices = maybeTexts(json['choices']) ?? const [];

  final String id;
  final String text;
  final List<String> choices;
}

class CompareBlock extends IdeaBlock {
  CompareBlock(super.json) : lean = json['lean'] as String?, options = listOf(json['options'], Choice.new);

  final String? lean;
  final List<Choice> options;
}

class Choice extends Model {
  Choice(super.json) : name = json['name']! as String, pros = textsOf(json['pros']), cons = textsOf(json['cons']);

  final String name;
  final List<String> pros;
  final List<String> cons;
}

class FlowBlock extends IdeaBlock {
  FlowBlock(super.json) : steps = listOf(json['steps'], FlowStep.new);

  final List<FlowStep> steps;
}

class FlowStep extends Model {
  FlowStep(super.json) : name = json['name']! as String, isNew = json['new'] as bool? ?? false;

  final String name;
  final bool isNew;
}

class CodeBlock extends IdeaBlock {
  CodeBlock(super.json) : items = listOf(json['items'], CodePlace.new);

  final List<CodePlace> items;
}

class CodePlace extends Model {
  CodePlace(super.json) : what = json['what']! as String, file = json['file']! as String;

  final String what;
  final String file;
}

class RelatedBlock extends IdeaBlock {
  RelatedBlock(super.json) : refs = textsOf(json['refs']);

  final List<String> refs;
}

class UnknownBlock extends IdeaBlock {
  const UnknownBlock(super.json);
}

enum IssueKind { bug, gap, follow, clean, unknown }

class IssueRow extends Row {
  IssueRow(super.json)
    : ref = json['ref']! as String,
      kind = wordOf(IssueKind.values, json['kind']! as String, IssueKind.unknown),
      title = json['title']! as String,
      project = json['project']! as String,
      goal = maybe(json['goal'], GoalLink.new),
      createdAt = dateOf(json['created_at']);

  final String ref;
  final IssueKind kind;
  final String title;
  final String project;
  final GoalLink? goal;
  final DateTime createdAt;

  @override
  String get id => ref;
}

class Issue extends IssueRow {
  Issue(super.json)
    : state = json['state']! as String,
      detail = json['detail'] as String?,
      said = json['said'] as String?,
      how = json['how'] as String?,
      cut = textsOf(json['cut']);

  final String state;
  final String? detail;
  final String? said;
  final String? how;
  final List<String> cut;
}
