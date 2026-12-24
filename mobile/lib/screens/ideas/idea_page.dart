import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../ideas/idea.dart';
import '../../ideas/reading.dart';
import '../../models/later.dart' hide Choice;
import '../../parts/buttons.dart';
import '../../parts/each_minute.dart';
import '../../parts/goal_thread.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../needs/long_text.dart';
import 'idea_questions.dart';
import 'idea_report.dart';

/// An idea: what research found, what it asks, and what to do with it.
class IdeaPlace extends Place {
  IdeaPlace(this.mac, this.ref);

  @override
  final String mac;
  @override
  final String ref;

  @override
  FrameTab get tab => FrameTab.ideas;

  @override
  Widget page(BuildContext context) => _IdeaPage(this, key: ValueKey('$mac $ref'));
}

class _IdeaPage extends StatefulWidget {
  const _IdeaPage(this.place, {super.key});

  final IdeaPlace place;

  @override
  State<_IdeaPage> createState() => _IdeaPageState();
}

class _IdeaPageState extends State<_IdeaPage> {
  late Frame _frame;
  IdeaDesk? _desk;
  String? _asked;
  var _isTyping = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _frame = Frame.of(context);
    final mac = _frame.macs[widget.place.mac];
    if (mac != null && !identical(mac, _desk?.mac)) {
      _desk?.dispose();
      _desk = IdeaDesk(mac, _frame, widget.place, widget.place.ref)..addListener(_heard);
      _asked = _desk!.question?.id;
    }
  }

  @override
  void dispose() {
    _desk?.dispose();
    super.dispose();
  }

  /// The next question takes the place of the one that was answered.
  void _heard() {
    final question = _desk?.question;
    if (question?.id == _asked) return;
    final isNext = _asked != null;
    _asked = question?.id;
    if (!isNext || !mounted) return;
    FocusManager.instance.primaryFocus?.unfocus();
    if (question != null) {
      SemanticsService.sendAnnouncement(View.of(context), question.text, Directionality.of(context)).ignore();
    }
  }

  @override
  Widget build(BuildContext context) => switch (_desk) {
    final desk? => ListenableBuilder(listenable: desk, builder: (context, _) => _page(context, desk)),
    null => const PageFrame(
      id: 'idea',
      title: 'Idea',
      leave: Leave.back,
      slivers: [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
    ),
  };

  Widget _page(BuildContext context, IdeaDesk desk) {
    final idea = desk.idea, reading = desk.reading, mac = desk.mac;
    final isOff = mac.isGone || desk.isBusy;
    final sendsAbove = _isTyping && Room.of(context).isShort && reading?.question != null;
    final detail = idea?.detail?.trim() ?? '';
    return PageFrame(
      id: 'idea',
      title: idea?.title ?? 'Idea',
      tone: reading?.tone ?? Tone.plain,
      leave: Leave.back,
      macs: [mac],
      refresh: desk.refresh,
      trailing: reading == null || !reading.hasMore
          ? null
          : Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                if (sendsAbove)
                  Pill(
                    'Send',
                    id: 'send-answer',
                    isSmall: true,
                    look: PillLook.main,
                    onTap: isOff ? null : () => desk.act(IdeaAct.answer),
                  ),
                GlyphButton(Glyph.more, id: 'more', label: 'More', onTap: () => _more(desk)),
              ],
            ),
      head: desk.isGone
          ? PageHead(title: 'This idea was deleted', type: TypeStyle.title, state: 'No longer there', glyph: Glyph.ideas, about: mac.name)
          : idea == null || reading == null
          ? null
          : EachMinute(
              builder: (context, _) => PageHead(
                title: idea.title,
                type: TypeStyle.title,
                state: desk.reading?.state,
                glyph: reading.glyph,
                tone: reading.tone,
                prose: detail.isEmpty ? null : detail,
                about: [idea.ref, idea.project, ?_frame.nameOf(mac)].join(' · '),
                under: const {IdeaStage.researching, IdeaStage.planning}.contains(reading.stage)
                    ? const GoalThread([Segment.running], tone: Tone.working)
                    : null,
              ),
            ),
      notice: _notice(desk, reading),
      actions: [
        if (!sendsAbove)
          for (final IdeaButton(:words, :id, :act, :isMain) in reading?.buttons ?? const <IdeaButton>[])
            Pill(
              words,
              id: id,
              look: isMain ? PillLook.main : PillLook.quiet,
              onTap: isOff && act != IdeaAct.openPlan ? null : () => desk.act(act),
            ),
      ],
      slivers: [
        if (idea != null && reading != null)
          SliverList.list(children: _contents(desk, idea, reading, isOff: isOff))
        else if (!desk.isGone)
          SliverToBoxAdapter(
            child: switch (desk.trouble) {
              // Nothing is read until the Mac is back, and the banner says why.
              _ when mac.isGone => const QuietBlock('Nothing read yet', id: 'unread'),
              final why? => QuietBlock(why, id: 'trouble'),
              null => const SkeletonRows(count: 3),
            },
          ),
      ],
    );
  }

  Widget? _notice(IdeaDesk desk, IdeaReading? reading) {
    final canAct = reading?.buttons.any((one) => one.act != IdeaAct.openPlan) ?? false;
    if (canAct || desk.deed.failure != null) {
      if (Reading.of(desk.mac).whyNothingCanBeSent case final why?) {
        return Notice(why, id: 'cannot-send', tone: Tone.idle);
      }
    }
    return switch (desk.deed.failure) {
      final failure? => Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (failure.canTryAgain)
            LinkWords(failure.act.again, id: 'again', onTap: desk.isBusy ? null : desk.again),
        ],
      ),
      null => null,
    };
  }

  List<Widget> _contents(IdeaDesk desk, Idea idea, IdeaReading reading, {required bool isOff}) {
    final round = idea.report, report = round?.report;
    final head = report == null ? null : headOf(report);
    final blocks = report?.blocks ?? const <IdeaBlock>[];
    return [
      if (reading.stage == IdeaStage.stopped)
        PageSection(id: 'why-stopped', title: 'Why it stopped', child: Prose(idea.error!)),
      if (round != null && round.stale && reading.hasMore && reading.stage != IdeaStage.stopped)
        PageSection(
          child: Notice(
            'The code has changed since this report.',
            id: 'stale',
            tone: Tone.idle,
            glyph: Glyph.clock,
            actions: [
              LinkWords(
                'Research again',
                id: 'research-again',
                onTap: isOff ? null : () => desk.act(IdeaAct.research),
              ),
            ],
          ),
        ),
      if (head != null && (head.gist != null || head.facts.isNotEmpty))
        PageSection(id: 'verdict', child: Verdict(gist: head.gist, facts: head.facts)),
      if (reading.answered.isNotEmpty || reading.question != null)
        PageSection(
          id: 'questions',
          child: IdeaQuestions(
            desk,
            answered: reading.answered,
            question: reading.question,
            isOff: isOff,
            onTyping: (isTyping) => setState(() => _isTyping = isTyping),
          ),
        ),
      // In this order, whatever order the report has them in.
      for (final block in blocks.whereType<CompareBlock>()) WaysSection(block),
      for (final block in blocks.whereType<FlowBlock>()) FlowSection(block),
      for (final (place, block) in blocks.whereType<PointsBlock>().indexed) PointsSection(block, id: 'points-${place + 1}'),
      for (final block in blocks.whereType<CodeBlock>()) CodeSection(block),
    ];
  }

  void _more(IdeaDesk desk) => openSheet<void>(context, (_) => _MoreSheet(desk)).ignore();
}

/// Looking into it again, or putting it by.
class _MoreSheet extends StatefulWidget {
  const _MoreSheet(this.desk);

  final IdeaDesk desk;

  @override
  State<_MoreSheet> createState() => _MoreSheetState();
}

class _MoreSheetState extends State<_MoreSheet> {
  var _isDropping = false;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.desk,
    builder: (context, _) {
      final desk = widget.desk;
      VoidCallback? doing(IdeaAct act) => desk.mac.isGone || desk.isBusy
          ? null
          : () {
              Navigator.of(context).pop();
              desk.act(act).ignore();
            };
      if (_isDropping) {
        // Nothing on this phone brings a dropped idea back.
        return SheetFrame(
          'Drop this idea?',
          id: 'drop-idea',
          back: () => setState(() => _isDropping = false),
          children: [
            Choice('Drop it', id: 'drop-it', glyph: Glyph.bin, isGrave: true, onTap: doing(IdeaAct.drop)),
            Choice('Keep it', id: 'keep-it', glyph: Glyph.back, onTap: () => Navigator.of(context).pop()),
          ],
        );
      }
      return SheetFrame(
        'Idea',
        id: 'idea-more',
        children: [
          if (desk.idea?.report != null)
            Choice('Research again', id: 'research-idea', glyph: Glyph.again, onTap: doing(IdeaAct.research)),
          Choice('Shelve it', id: 'shelve-idea', glyph: Glyph.clock, onTap: doing(IdeaAct.shelve)),
          Choice(
            'Drop it',
            id: 'drop-idea',
            glyph: Glyph.bin,
            isGrave: true,
            onTap: doing(IdeaAct.drop) == null ? null : () => setState(() => _isDropping = true),
          ),
        ],
      );
    },
  );
}
