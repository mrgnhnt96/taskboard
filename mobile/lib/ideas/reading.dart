import '../frame/times.dart';
import '../models/later.dart';
import '../models/work.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';

/// Something the owner can do with an idea.
enum IdeaAct { answer, plan, research, stop, shelve, drop, openPlan }

enum IdeaStage { fresh, researching, stopped, asking, reported, planning, ready, planned, shelved, dropped }

class IdeaButton {
  const IdeaButton(this.words, this.id, this.act, {this.isMain = false});

  final String words;
  final String id;
  final IdeaAct act;
  final bool isMain;
}

/// How an idea is said to be, and in which colour. Nothing is said of one that waits for nobody.
extension IdeaLook on IdeaRow {
  (String?, Tone) look({bool isPlanReady = false, bool hasDraft = false, required DateTime now}) {
    if (isPlanReady) return ('Plan ready', Tone.needs);
    if (planning) return ('Planning', Tone.working);
    return switch (state) {
      IdeaState.digging => (['Researching', ?_researched(now)].join(', '), Tone.working),
      IdeaState.reported when questions > 0 => ('${hasDraft ? 'Draft · ' : ''}$_questions', Tone.needs),
      IdeaState.reported => ('Report ready', Tone.done),
      IdeaState.planned => ('Planned', Tone.idle),
      IdeaState.shelved => ('Shelved', Tone.idle),
      IdeaState.dropped => ('Dropped', Tone.idle),
      _ => (null, Tone.idle),
    };
  }

  /// How long it's been researched: `1 min` from the start, as the design has it.
  String? _researched(DateTime now) {
    final since = researchingSince, latest = now.subtract(const Duration(minutes: 1));
    return since == null ? null : spanWords(since.isAfter(latest) ? latest : since, now: now);
  }

  String get _questions => questions == 1 ? '1 question' : '$questions questions';
}

/// An idea as its page shows it, out of what the Mac says of it and of the goal it became.
class IdeaReading {
  const IdeaReading._(
    this.stage,
    this.state,
    this.tone, {
    this.glyph = Glyph.ideas,
    this.buttons = const [],
    this.answered = const [],
    this.question,
  });

  /// `hasDraft` when an answer to the open question is chosen or written but not sent, `canStop` when its Mac can stop
  /// research.
  factory IdeaReading(Idea idea, {Goal? goal, bool hasDraft = false, bool canStop = false, required DateTime now}) {
    final round = idea.report, answers = round?.answers ?? const <String, String>{};
    final asked = [...?round?.report?.blocks?.whereType<QuestionBlock>()];
    final answered = [
      for (final QuestionBlock(:id, :text) in asked)
        if (answers[id] case final answer?) (question: text, answer: answer),
    ];
    IdeaReading reading(
      IdeaStage stage, {
      (String?, Tone)? look,
      Glyph glyph = Glyph.ideas,
      List<IdeaButton> buttons = const [],
      QuestionBlock? question,
    }) {
      final (state, tone) = look ?? idea.look(now: now);
      return IdeaReading._(
        stage,
        state ?? 'Idea',
        tone,
        glyph: glyph,
        buttons: buttons,
        answered: answered,
        question: question,
      );
    }

    if (idea.goal != null) {
      final isReady = goal?.state == GoalState.ready;
      return reading(
        isReady ? IdeaStage.ready : IdeaStage.planned,
        look: idea.look(isPlanReady: isReady, now: now),
        buttons: [IdeaButton('Open the plan', 'open-plan', IdeaAct.openPlan, isMain: isReady)],
      );
    }
    if (idea.planning) return reading(IdeaStage.planning);
    switch (idea.state) {
      case IdeaState.digging:
        return reading(
          IdeaStage.researching,
          buttons: [if (canStop) const IdeaButton('Stop researching', 'stop-research', IdeaAct.stop)],
        );
      case IdeaState.shelved:
        return reading(IdeaStage.shelved);
      case IdeaState.dropped:
        return reading(IdeaStage.dropped);
      case IdeaState.planned:
        return reading(IdeaStage.planned);
      default:
    }
    if (idea.error != null) {
      return reading(
        IdeaStage.stopped,
        look: ('Research stopped', Tone.failed),
        glyph: Glyph.stop,
        buttons: const [
          IdeaButton('Plan it anyway', 'plan', IdeaAct.plan),
          IdeaButton('Research again', 'research', IdeaAct.research, isMain: true),
        ],
      );
    }
    if (idea.state != IdeaState.reported) {
      return reading(
        IdeaStage.fresh,
        look: ('Idea', Tone.plain),
        buttons: const [
          IdeaButton('Plan it', 'plan', IdeaAct.plan),
          IdeaButton('Research it', 'research', IdeaAct.research, isMain: true),
        ],
      );
    }
    final open = idea.questions > 0 ? asked.where((one) => !answers.containsKey(one.id)).firstOrNull : null;
    if (open != null) {
      final words = hasDraft
          ? 'Send and plan'
          : answered.isEmpty
          ? 'Plan it without answers'
          : 'Plan it anyway';
      return reading(
        IdeaStage.asking,
        question: open,
        buttons: [
          IdeaButton(words, 'plan', IdeaAct.plan),
          const IdeaButton('Send answer', 'send-answer', IdeaAct.answer, isMain: true),
        ],
      );
    }
    final when = round?.finishedAt;
    return reading(
      IdeaStage.reported,
      look: (when == null ? 'Report ready' : 'Report from ${timeWords(when, now: now)}', Tone.plain),
      buttons: const [IdeaButton('Plan it', 'plan', IdeaAct.plan, isMain: true)],
    );
  }

  final IdeaStage stage;
  final String state;
  final Tone tone;
  final Glyph glyph;
  final List<IdeaButton> buttons;
  final List<({String question, String answer})> answered;

  /// The first question without an answer.
  final QuestionBlock? question;

  /// It can be looked into again, or put by.
  bool get hasMore =>
      const {IdeaStage.fresh, IdeaStage.stopped, IdeaStage.asking, IdeaStage.reported}.contains(stage);
}

/// The headline of a report and its few facts. Old reports have only a verdict and why.
({String? gist, List<(Glyph?, String)> facts}) headOf(IdeaReport report) {
  var gist = report.why, fit = report.verdict;
  String? size, risk;
  for (final block in report.blocks ?? const <IdeaBlock>[]) {
    if (block is GistBlock) gist = block.text;
    if (block is ScorecardBlock) ScorecardBlock(:fit, :size, :risk) = block;
  }
  return (
    gist: gist,
    facts: [
      ?switch (fit) {
        'fits' => (Glyph.tick, 'Fits'),
        'partly' => (Glyph.question, 'Partly fits'),
        'doesnt_fit' => (Glyph.no, 'Doesn’t fit'),
        _ => null,
      },
      if (const {'s': 'Small', 'm': 'Medium', 'l': 'Large'}[size] case final size?) (null, '$size size'),
      if (const {'low': 'Low', 'medium': 'Medium', 'high': 'High'}[risk] case final risk?) (null, '$risk risk'),
    ],
  );
}
