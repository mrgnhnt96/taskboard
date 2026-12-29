import 'package:flutter/widgets.dart' hide Row;
import 'package:material_ui/material_ui.dart' show SelectionArea;

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/needs.dart';
import '../../models/shared.dart';
import '../../models/work.dart';
import '../../native/phone.dart';
import '../../needs/draft.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../parts/undo_bar.dart';
import '../../store/contents.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../compose/attachments.dart';
import '../plan/plan_page.dart';
import '../releases/cut_page.dart';
import '../work/goal_page.dart';
import '../work/work_rows.dart';
import 'bits.dart';
import 'later_sheet.dart';
import 'matter_body.dart';
import 'matter_page.dart';
import 'other_sheet.dart';
import 'send_back_sheet.dart';
import 'watched.dart';

/// One thing that needs the owner: what it's about, and what can be done.
class MatterView extends StatefulWidget {
  const MatterView(this.matter, {super.key});

  final Matter matter;

  @override
  State<MatterView> createState() => _MatterViewState();
}

class _MatterViewState extends State<MatterView> {
  /// The field for the only question's own words.
  final _words = FocusNode();
  var _isTyping = false;

  Matter get _matter => widget.matter;

  @override
  void initState() {
    super.initState();
    _matter.mac.addListener(_heard);
    WidgetsBinding.instance.addPostFrameCallback((_) => _heard());
  }

  @override
  void dispose() {
    _matter.mac.removeListener(_heard);
    _words.dispose();
    super.dispose();
  }

  /// The list no longer had it, so its Mac says what became of it.
  void _heard() {
    if (_matter.missed > 0 && _matter.mac.isConnected) _matter.check();
  }

  void _leave() {
    if (mounted) Frame.read(context).go(FrameTab.needs);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([_matter, _matter.mac]),
    builder: (context, _) {
      final item = _matter.item, isOff = _matter.isOff;
      final ref = item.ref == _matter.goalRef ? null : item.ref;
      // Typing sideways leaves no height for a bar, so Send is beside the field.
      final sendsBeside = _isTyping && Room.of(context).isShort;
      return Watched<Task>(
        _matter.mac,
        ref,
        read: (mac, ref) => mac.task(ref),
        builder: (context, task) => PageFrame(
          id: 'item',
          title: Said.plain(item.headline),
          tone: _matter.tone,
          leave: Leave.back,
          leaveLabel: FrameTab.needs.title,
          trailing: _matter.canPutOff
              ? BarPill(
                  'Later',
                  id: 'later',
                  glyph: Glyph.clock,
                  picks: false,
                  onTap: isOff ? null : () => openLater(context, _matter, didLeave: _leave),
                )
              : null,
          head: MatterHead(_matter),
          refresh: _matter.refresh,
          actions: sendsBeside || _matter.isUploading ? const [] : _actions(context, task),
          notice: sendsBeside ? null : _notice,
          instead: _matter.isUploading ? SendingFiles(_matter) : sendsBeside ? null : _missing(context),
          after: _matter.canTakeBack && !sendsBeside ? _nextLink(context) : null,
          slivers: [
            SliverToBoxAdapter(
              child: Focus(
                canRequestFocus: false,
                skipTraversal: true,
                onFocusChange: (isTyping) => setState(() => _isTyping = isTyping),
                child: SelectionArea(
                  child: MatterBody(_matter, task: task, words: _words, sendsBeside: sendsBeside),
                ),
              ),
            ),
          ],
        ),
      );
    },
  );

  Widget? get _notice {
    final mac = _matter.mac, isDone = _matter.outcome != null && !_matter.canTakeBack;
    if (isDone) return null;
    if (Reading.of(mac).whyNothingCanBeSent case final why?) {
      return Notice(
        why,
        id: 'cannot-send',
        tone: Tone.idle,
        actions: [LinkWords('Try again', id: 'try-again', onTap: mac.tryNow)],
      );
    }
    return _matter.deed.failure == null ? null : DeedNotice(_matter.deed);
  }

  /// What the answer still needs before it can be sent.
  Widget? _missing(BuildContext context) {
    if (_matter.outcome != null || _matter.item.kind != NeedsKind.question || _matter.isReady) return null;
    final questions = _matter.questions;
    final words = switch (questions) {
      _ when questions.length > 1 => 'Answer each of the ${questions.length} questions.',
      _ when _matter.takesWords && questions.every((one) => one.options.isEmpty) => 'Write your answer.',
      _ when _matter.takesWords => 'Pick an answer or write your own.',
      _ => 'Pick an answer.',
    };
    return ConstrainedBox(
      constraints: const BoxConstraints(minHeight: Measure.button),
      child: Align(
        alignment: Alignment.centerLeft,
        heightFactor: 1,
        child: Semantics(
          identifier: 'missing',
          container: true,
          child: Words(words, TypeStyle.meta, color: Palette.of(context).faint),
        ),
      ),
    );
  }

  Matter? _next(BuildContext context) => Frame.of(context).needsDesk.next(after: _matter);
  String _nextWords(Matter? next) => next == null ? 'Back to Needs me' : 'Next: ${Said.plain(next.item.headline)}';
  void _open(Matter? next) => next == null ? _leave() : Frame.read(context).replace(MatterPlace.of(next));

  Widget _nextLink(BuildContext context) {
    final next = _next(context);
    return Center(child: LinkWords(_nextWords(next), id: 'next', onTap: () => _open(next)));
  }

  void _dismiss() {
    final frame = Frame.read(context), matter = _matter;
    matter
        .dismiss(
          then: () {
            frame.offer(Undo('Dismissed.', act: () => matter.undoDismiss().ignore()));
            _leave();
          },
        )
        .ignore();
  }

  Future<void> _change() async {
    await _matter.change(
      then: () {
        if (mounted && _matter.item.questions.every((one) => one.options.isEmpty)) _words.requestFocus();
      },
    );
  }

  List<Pill> _actions(BuildContext context, Task? task) {
    final item = _matter.item, isOff = _matter.isOff, frame = Frame.of(context);
    VoidCallback? unlessOff(VoidCallback act) => isOff ? null : act;
    if (_matter.canTakeBack) {
      return [
        Pill('Change answer', id: 'change', onTap: unlessOff(_change)),
        Pill('Send now', id: 'send', look: PillLook.main, onTap: unlessOff(_matter.sendHeld)),
      ];
    }
    if (_matter.outcome != null) {
      final next = _next(context);
      return [Pill(_nextWords(next), id: 'next', onTap: () => _open(next))];
    }
    Pill main(String words, String id, Can can, VoidCallback act) => Pill(
      words,
      id: id,
      look: PillLook.main,
      glyph: item.faceId.contains(can) ? Glyph.face : null,
      onTap: unlessOff(act),
    );
    switch (item.kind) {
      case NeedsKind.question when _matter.isReady:
        return sendPills(context, _matter);
      case NeedsKind.question:
        return const [];
      case NeedsKind.design:
        return [
          if (_matter.can(Can.changes))
            Pill('Send back', id: 'send-back', onTap: unlessOff(() => openSendBack(context, _matter))),
          if (_matter.can(Can.approve)) main('Approve', 'approve', Can.approve, _matter.approve),
        ];
      case NeedsKind.todo:
        return [
          if (const [Can.notNeeded, Can.cantDo, Can.waiting].any(_matter.can))
            Pill.round(
              Glyph.more,
              id: 'other',
              label: 'Other answers',
              onTap: unlessOff(() => openOther(context, _matter, didLeave: _leave)),
            ),
          if (_matter.can(Can.done)) main('Done', 'done', Can.done, _matter.markDone),
        ];
      case NeedsKind.stage when _matter.can(Can.continue_):
        return [main('Continue', 'continue', Can.continue_, _matter.carryOn)];
      case NeedsKind.failed:
        final stage = _stage(frame);
        return [
          if (stage != null)
            Pill(
              'Go on without it',
              id: 'skip',
              glyph: stage.faceId.contains(Can.continue_) ? Glyph.face : null,
              onTap: unlessOff(() => _matter.skip(stage)),
            ),
          if (_matter.can(Can.tryAgain)) main('Try again', 'try-again', Can.tryAgain, _matter.tryAgain),
        ];
      case NeedsKind.lost when _matter.can(Can.resume):
        return [main('Restart', 'restart', Can.resume, _matter.restart)];
      case NeedsKind.plan when _matter.can(Can.run):
        return [main('Run', 'run', Can.run, _matter.run)];
      case _:
        return [
          if (_matter.can(Can.dismiss)) Pill('Dismiss', id: 'dismiss', onTap: unlessOff(_dismiss)),
          if (_matter.can(Can.rejectFix))
            Pill('Reject', id: 'reject', onTap: unlessOff(() => _matter.settleHold(approve: false))),
          if (_matter.can(Can.approveFix))
            main('Approve', 'approve', Can.approveFix, () => _matter.settleHold(approve: true)),
          if ((item.project, item.release) case (final project?, final release?))
            Pill(
              'Cut again',
              id: 'cut-again',
              look: PillLook.main,
              onTap: () => frame.push(
                CutPlace(_matter.mac.id, project: project, again: (name: release, notes: null)),
              ),
            ),
          if (item.plan case final plan?)
            Pill('Open the plan', id: 'open-plan', onTap: () => frame.open(PlanPlace(_matter.mac.id, plan))),
          if (task?.pr?.url case final url? when item.kind == NeedsKind.alert && url.startsWith('https://'))
            Pill('Open pull request', id: 'open-pr', onTap: () => Phone.open(url).ignore()),
        ];
    }
  }

  /// The stop that a failed task holds up, which can go on without it.
  NeedsItem? _stage(Frame frame) {
    final goal = _matter.item.goal?.ref;
    if (goal == null) return null;
    for (final one in frame.needsDesk.items.rows) {
      final NeedsItem(:kind, :ref) = one.item;
      if (one.mac.id == _matter.mac.id && kind == NeedsKind.stage && ref == goal) return one.item;
    }
    return null;
  }
}

/// What it is, on its state's own colour.
class MatterHead extends StatelessWidget {
  const MatterHead(this.matter, {super.key});

  final Matter matter;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), item = matter.item;
    final about = [
      ?item.ref,
      ?item.project,
      matter.mac.name,
      if (matter.outcome == null) ?holdsWords(matter),
    ].join(' · ');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: Sides.of(context) + const EdgeInsets.only(top: Space.related, bottom: Space.gutter),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              StateLine(matter),
              const SizedBox(height: Space.related),
              Semantics(
                identifier: 'title',
                container: true,
                header: true,
                child: Said(item.headline, TypeStyle.title, color: palette.text),
              ),
              const SizedBox(height: Space.inside),
              Semantics(
                identifier: 'about',
                container: true,
                child: Words(about, TypeStyle.meta, color: palette.prose),
              ),
              if (item.goal case final goal? when goal.name != item.title)
                GoalButton(goal, onTap: () => Frame.read(context).push(GoalPlace(matter.mac.id, goal.ref))),
            ],
          ),
        ),
        MatterThread(matter),
      ],
    );
  }
}
