import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter/widgets.dart' as widgets show Row;

import '../../api/act.dart';
import '../../frame/frame.dart';
import '../../models/work.dart';
import '../../needs/deed.dart';
import '../../needs/look.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/goal_thread.dart';
import '../../parts/notice.dart';
import '../../parts/press.dart';
import '../../parts/undo_bar.dart';
import '../../store/contents.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import 'watched.dart';

/// What it is and how long it waited, or what became of it.
class StateLine extends StatelessWidget {
  const StateLine(this.matter, {super.key});

  final Matter matter;

  @override
  Widget build(BuildContext context) {
    final color = Palette.of(context).shades(matter.tone).onTint;
    return Semantics(
      identifier: 'state',
      container: true,
      liveRegion: matter.outcome != null,
      child: AnimatedSwitcher(
        duration: Motion.fade.duration,
        layoutBuilder: (now, before) => Stack(alignment: Alignment.centerLeft, children: [...before, ?now]),
        child: widgets.Row(
          key: ValueKey(matter.outcome),
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.related,
          children: [
            GlyphIcon(matter.glyph, size: 20, color: color, line: TypeStyle.metaStrong),
            Expanded(child: Words(matter.state, TypeStyle.metaStrong, color: color)),
          ],
        ),
      ),
    );
  }
}

/// How much stands still until it's dealt with.
String? holdsWords(Matter matter) => switch (matter.item.holds) {
  null || <= 0 => null,
  1 => 'Holds 1 task',
  final count => 'Holds $count tasks',
};

/// The goal it belongs to. Its own part of it turns into what became of it.
class MatterThread extends StatefulWidget {
  const MatterThread(this.matter, {super.key});

  final Matter matter;

  @override
  State<MatterThread> createState() => _MatterThreadState();
}

class _MatterThreadState extends State<MatterThread> {
  /// How the goal was when it ended. The Mac's own count follows later, and would move it twice.
  List<Segment>? _ended;

  List<Segment> _segments(GoalRow goal) {
    final outcome = widget.matter.outcome;
    if (outcome == null) {
      _ended = null;
      return GoalThread.segmentsOf(goal);
    }
    if (_ended case final ended?) return ended;
    final segments = GoalThread.segmentsOf(goal), at = segments.indexOf(Segment.current);
    if (at >= 0) segments[at] = outcome.segment;
    return _ended = segments;
  }

  @override
  Widget build(BuildContext context) => switch (widget.matter.goalRef) {
    null => const SizedBox.shrink(),
    final ref => Watched<Goal>(
      widget.matter.mac,
      ref,
      read: (mac, ref) => mac.goal(ref),
      builder: (_, goal) => switch (goal) {
        final row? when row.total > 0 => GoalThread(_segments(row), tone: widget.matter.item.kind.tone),
        _ => const SizedBox(height: 14),
      },
    ),
  };
}

/// What went wrong with the last thing asked, and asking again.
class DeedNotice extends StatelessWidget {
  const DeedNotice(this.deed, {super.key, this.isOff = false});

  final Deed deed;
  final bool isOff;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: deed,
    builder: (context, _) => switch (deed.failure) {
      final failure? => Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        actions: [
          if (failure.canTryAgain)
            LinkWords(failure.act.again, id: 'again', onTap: isOff || deed.doing != null ? null : deed.again),
        ],
      ),
      null => const SizedBox.shrink(),
    },
  );
}

/// Sending the answer: at once, or when work hours start.
List<Pill> sendPills(BuildContext context, Matter matter, {bool isOnTint = false}) {
  final isOff = matter.isOff || !matter.isReady, morning = matter.morning;
  return [
    if (morning != null)
      Pill(
        'Send $morning',
        id: 'send-later',
        label: 'Send $morning, when work hours start',
        look: isOnTint ? PillLook.raised : PillLook.quiet,
        onTap: isOff ? null : () => _sendLater(Frame.read(context), matter),
      ),
    Pill('Send now', id: 'send', look: PillLook.main, onTap: isOff ? null : matter.send),
  ];
}

Future<void> _sendLater(Frame frame, Matter matter) async {
  await matter.send(AnswerWhen.morning);
  final outcome = matter.outcome;
  if (outcome != null && matter.canTakeBack) frame.offer(Undo(outcome.words, act: matter.change));
}

/// One of the answers to pick from.
class AnswerRow extends StatelessWidget {
  const AnswerRow(
    this.label, {
    super.key,
    required this.id,
    required this.isChosen,
    required this.onTap,
    this.about,
    this.isOneOfMany = false,
  });

  final String label;
  final String id;
  final bool isChosen;
  final VoidCallback? onTap;
  final String? about;

  /// More than one can be chosen.
  final bool isOneOfMany;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isOff = onTap == null;
    final radius = BorderRadius.circular(Corner.control);
    return Press(
      id: id,
      onTap: onTap,
      isChosen: isChosen,
      corner: Corner.control,
      builder: (_, isPressed) => Container(
        constraints: const BoxConstraints(minHeight: Measure.button),
        decoration: BoxDecoration(
          color: isOff ? null : isPressed ? palette.sunken : palette.raised,
          borderRadius: radius,
        ),
        // Over it, so that a thicker border moves nothing.
        foregroundDecoration: BoxDecoration(
          borderRadius: radius,
          border: isChosen
              ? Border.all(color: isOff ? palette.outline : palette.primary, width: 2)
              : Border.all(color: palette.divider),
        ),
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.item),
        child: widgets.Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.item,
          children: [
            SizedBox(
              height: TypeStyle.body.lineHeight(context),
              child: Center(child: _Dot(isChosen: isChosen, isOff: isOff, isSquare: isOneOfMany)),
            ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Said(label, TypeStyle.body, color: isOff ? palette.faint : palette.text),
                  if (about case final about? when !about.isBlank) Said(about, TypeStyle.meta, color: palette.prose),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Dot extends StatelessWidget {
  const _Dot({required this.isChosen, required this.isOff, required this.isSquare});

  final bool isChosen;
  final bool isOff;
  final bool isSquare;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), color = isOff ? palette.outline : palette.primary;
    return AnimatedContainer(
      duration: Motion.press.duration,
      width: 24,
      height: 24,
      decoration: BoxDecoration(
        borderRadius: BorderRadius.circular(isSquare ? Corner.tag : 12),
        color: isChosen ? color : color.withValues(alpha: 0),
        border: Border.all(color: isChosen ? color : palette.outline, width: 2),
      ),
      child: isChosen ? const Center(child: GlyphIcon(Glyph.tick, size: 16, color: Palette.onPrimary)) : null,
    );
  }
}
