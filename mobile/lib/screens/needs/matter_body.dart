import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../frame/page_frame.dart';
import '../../frame/times.dart';
import '../../models/needs.dart';
import '../../models/work.dart';
import '../../needs/draft.dart';
import '../../needs/matter.dart';
import '../../parts/rows.dart';
import '../../store/contents.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'attached_links.dart';
import 'long_text.dart';
import 'question_parts.dart';
import 'reply_files.dart';
import 'watched.dart';

/// What there is to read, and what there is to answer beside it where that fits.
class MatterBody extends StatelessWidget {
  const MatterBody(this.matter, {super.key, required this.task, required this.words, required this.sendsBeside});

  final Matter matter;

  /// The task it's about, once it came.
  final Task? task;
  final FocusNode words;
  final bool sendsBeside;

  NeedsItem get _item => matter.item;

  @override
  Widget build(BuildContext context) {
    if (_item.kind == NeedsKind.plan && matter.goalRef != null) {
      return Watched<Goal>(
        matter.mac,
        matter.goalRef,
        read: (mac, ref) => mac.goal(ref),
        builder: (context, goal) => _columns(_text, [?_background(), ?_stages(goal)]),
      );
    }
    return switch (_item.kind) {
      NeedsKind.question when matter.outcome == null => _columns(
        [?_background()],
        [
          PageSection(
            child: QuestionParts(matter, words: words, sendsBeside: sendsBeside),
          ),
        ],
      ),
      NeedsKind.question => _columns([?_said], [?_background()]),
      NeedsKind.design => _columns([PageSection(child: AttachedLinks.design(matter))], [?_changes]),
      NeedsKind.todo => _columns([
        ?_steps,
        _links,
        if (ReplyFiles.isIn(matter)) PageSection(id: 'reply-files', child: ReplyFiles(matter)),
      ], [?_background('Why it’s yours')]),
      NeedsKind.stage => _columns(
        [..._text, if (_item.finished case final finished? when finished.isNotEmpty) _list('finished', 'Finished', finished)],
        [if (_item.next case final next? when next.isNotEmpty) _list('ahead', 'Next', next, isAhead: true)],
      ),
      NeedsKind.failed => _columns([
        if (!_item.text.isBlank)
          PageSection(id: 'what-failed', title: 'What failed', child: LongText.output(matter)),
      ], [
        ?_background(),
        if (_item.waiting case final waiting? when waiting.isNotEmpty)
          _list('waiting', 'Waiting on it', waiting, isAhead: true),
      ]),
      NeedsKind.lost => _columns(_text, [?_lastUpdate]),
      _ => _columns(_text, [?_background()]),
    };
  }

  /// Side by side when the phone is sideways, and in one column when there's only one of them.
  Widget _columns(List<Widget> first, List<Widget> second) => LayoutBuilder(
    builder: (context, box) {
      final isWide = box.maxWidth >= 640 && first.isNotEmpty && second.isNotEmpty, sides = Sides.of(context);
      return Padding(
        padding: const EdgeInsets.only(bottom: Space.group),
        child: isWide
            ? Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(
                    child: Sides(left: sides.left, right: Space.gutter, child: _column(first)),
                  ),
                  Expanded(
                    child: Sides(left: Space.gutter, right: sides.right, child: _column(second)),
                  ),
                ],
              )
            : _column([...first, ...second]),
      );
    },
  );

  Widget _column(List<Widget> parts) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: parts);

  List<Widget> get _text => [
    if (!_item.text.isBlank && _item.text != _item.headline)
      PageSection(id: 'text', child: LongText(matter, field: 'text', text: _item.text)),
  ];

  Widget? _background([String title = 'Background']) => switch (_item.background) {
    final text? when !text.isBlank => PageSection(
      id: 'background',
      title: title,
      child: LongText.background(matter, text: text),
    ),
    _ => null,
  };

  Widget? get _said => switch (matter.said) {
    final said? when !said.isBlank => PageSection(
      id: 'answer',
      title: matter.outcome!.isElsewhere ? 'The answer' : 'Your answer',
      child: matter.heldFiles.isEmpty
          ? Prose(said)
          : Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: Space.related,
              children: [Prose(said), SentFiles(matter)],
            ),
    ),
    _ => null,
  };

  Widget? get _changes => switch (_item.changes ?? task?.result ?? _item.background) {
    final text? when !text.isBlank => PageSection(
      id: 'changes',
      title: 'What it changes',
      child: text == _item.changes ? LongText(matter, field: 'changes', text: text) : Passage(text),
    ),
    _ => null,
  };

  Widget get _links => AttachedLinks(matter);

  Widget? get _steps {
    if (_item.steps case final steps? when steps.isNotEmpty) {
      return PageSection(
        id: 'steps',
        title: 'Steps',
        child: _Rows([
          for (final (at, step) in steps.indexed)
            (mark: (color) => Words('${at + 1}', TypeStyle.bold, color: color), width: 24, text: step),
        ]),
      );
    }
    if (task?.detail case final detail? when !detail.isBlank) {
      return PageSection(id: 'steps', title: 'Steps', child: Prose(detail));
    }
    if (_item.text.isBlank || _item.text == _item.headline) return null;
    return PageSection(id: 'steps', title: 'Steps', child: LongText(matter, field: 'text', text: _item.text));
  }

  Widget _list(String id, String title, List<String> tasks, {bool isAhead = false}) => PageSection(
    id: id,
    title: title,
    child: _Rows([
      for (final task in tasks) (mark: (_) => isAhead ? const _Pip() : const _Tick(), width: 20, text: task),
    ]),
  );

  /// What the agent last said, when nothing else tells how far it got.
  Widget? get _lastUpdate {
    final background = _item.background, latest = task?.latest;
    final isLatest = background == null || background.isBlank;
    if (isLatest && (latest == null || latest.isBlank)) return null;
    final when = task == null ? null : timeWords(task!.updatedAt, now: clock.now());
    return PageSection(
      id: 'last-update',
      title: ['Last update', ?when].join(', '),
      child: isLatest ? Passage(latest!) : LongText.background(matter, text: background),
    );
  }

  Widget? _stages(Goal? goal) {
    if (goal == null || goal.waves.isEmpty) return null;
    return PageSection(
      id: 'stages',
      title: 'Stages',
      child: _Rows([
        for (final wave in goal.waves)
          (
            mark: (_) => const _Pip(),
            width: 20,
            text: '${wave.name ?? 'Stage ${wave.wave}'} · ${wave.total} ${wave.total == 1 ? 'task' : 'tasks'}',
          ),
      ]),
    );
  }
}

typedef _Line = ({Widget Function(Color color) mark, double width, String text});

class _Rows extends StatelessWidget {
  const _Rows(this.lines);

  final List<_Line> lines;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: Space.item,
    children: [
      for (final (:mark, :width, :text) in lines)
        MergeSemantics(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: Space.item,
            children: [
              ConstrainedBox(
                constraints: BoxConstraints(minWidth: width, minHeight: TypeStyle.body.lineHeight(context)),
                child: Align(
                  alignment: Alignment.centerLeft,
                  widthFactor: 1,
                  heightFactor: 1,
                  child: mark(Palette.of(context).faint),
                ),
              ),
              Expanded(child: Prose(text)),
            ],
          ),
        ),
    ],
  );
}

/// As in a goal's thread: done, and still to come.
class _Tick extends StatelessWidget {
  const _Tick();

  @override
  Widget build(BuildContext context) =>
      GlyphIcon(Glyph.tick, size: 20, color: Palette.of(context).shades(Tone.done).color, line: TypeStyle.body);
}

class _Pip extends StatelessWidget {
  const _Pip();

  @override
  Widget build(BuildContext context) => Container(
    width: 20,
    height: 6,
    decoration: BoxDecoration(border: Border.all(color: Palette.of(context).outline)),
  );
}
