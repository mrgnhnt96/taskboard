import 'package:flutter/widgets.dart';

import '../../frame/dock.dart';
import '../../frame/frame.dart';
import '../../models/needs.dart';
import '../../needs/draft.dart';
import '../../needs/look.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rising.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../compose/attachments.dart';
import 'bits.dart';
import 'matter_page.dart';
import 'reply_files.dart';

/// `question-T3`. The board's own ref, so that a test finds the same row again.
String rowId(NeedsItem item) =>
    '${item.kind == NeedsKind.unknown ? 'alert' : item.kind.name}-${item.ref ?? item.key}';

/// What waits first, on the colour of the header. A question with short answers is answered right here.
class Lead extends StatefulWidget {
  const Lead(this.matter, {super.key});

  final Matter matter;

  @override
  State<Lead> createState() => _LeadState();
}

class _LeadState extends State<Lead> {
  final _send = GlobalKey();
  late var _wasReady = widget.matter.isReady;

  /// What sends the answer comes under the answers, where the tabs may be over it.
  void _showSend() {
    if (!mounted) return;
    final button = _send.currentContext?.findRenderObject() as RenderBox?;
    final scroll = PrimaryScrollController.maybeOf(context);
    if (button == null || !button.attached || scroll == null || !scroll.hasClients) return;
    final room = Room.of(context);
    final end = MediaQuery.sizeOf(context).height - (room.hasRail ? room.edges.bottom : DockRoom.of(context));
    final hidden = button.localToGlobal(Offset(0, button.size.height)).dy + Space.item - end;
    if (hidden <= 0) return;
    final to = (scroll.offset + hidden).clamp(0.0, scroll.position.maxScrollExtent);
    Motion.isStill(context)
        ? scroll.jumpTo(to)
        : scroll.animateTo(to, duration: Motion.move.duration, curve: Motion.move.curve).ignore();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.matter,
    builder: (context, _) {
      final matter = widget.matter, isReady = matter.isReady;
      if (isReady && !_wasReady) WidgetsBinding.instance.addPostFrameCallback((_) => _showSend());
      _wasReady = isReady;
      final options = matter.outcome == null ? matter.item.quickOptions : null;
      final answers = options == null || options.isEmpty ? null : _answers(matter, options);
      final isBeside = answers != null && Room.of(context).isShort && !Room.of(context).isLargeText;
      return Semantics(
        identifier: 'mac-${matter.mac.id}',
        container: true,
        explicitChildNodes: true,
        child: Semantics(
          identifier: rowId(matter.item),
          container: true,
          explicitChildNodes: true,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Padding(
                padding: Sides.of(context) + const EdgeInsets.only(top: Space.related, bottom: Space.gutter),
                child: isBeside
                    ? Row(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        spacing: Space.section,
                        children: [
                          Expanded(child: _Lines([_What(matter), ..._doing(context, matter, answers)])),
                          Expanded(child: _Lines(answers)),
                        ],
                      )
                    : _Lines([_What(matter), ...?answers, ..._doing(context, matter, answers)]),
              ),
              MatterThread(matter),
            ],
          ),
        ),
      );
    },
  );

  List<Widget> _answers(Matter matter, List<Option> options) => [
    for (final (place, option) in options.indexed)
      AnswerRow(
        option.label,
        id: 'answer-${place + 1}',
        isChosen: matter.isPicked(place),
        onTap: matter.isOff ? null : () => matter.choose(place),
      ),
  ];

  List<Widget> _doing(BuildContext context, Matter matter, List<Widget>? answers) => [
    if (matter.deed.failure != null) DeedNotice(matter.deed, isOff: matter.isOff),
    if (matter.outcome == null)
      if (answers == null)
        ButtonRow([
          Pill(
            matter.item.kind.opening,
            id: 'open',
            look: PillLook.main,
            onTap: () => Frame.read(context).push(MatterPlace.of(matter)),
          ),
        ])
      else if (matter.isUploading)
        SendingFiles(matter, isInBar: false)
      else if (matter.isReady) ...[
        if (ReplyFiles.isIn(matter)) ReplyFiles(matter),
        Rising(child: ButtonRow(key: _send, sendPills(context, matter, isOnTint: true))),
      ],
  ];
}

class _Lines extends StatelessWidget {
  const _Lines(this.lines);

  final List<Widget> lines;

  @override
  Widget build(BuildContext context) =>
      Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: Space.related, children: lines);
}

/// What it is. A press opens its page.
class _What extends StatelessWidget {
  const _What(this.matter);

  final Matter matter;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), onTint = palette.shades(matter.tone).onTint;
    final style = TypeStyle.title, holds = holdsWords(matter);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.related,
      children: [
        StateLine(matter),
        Press(
          id: 'title',
          hint: matter.item.kind.opening,
          onTap: () => Frame.read(context).push(MatterPlace.of(matter)),
          corner: Corner.tag,
          builder: (_, isPressed) => Opacity(
            opacity: isPressed ? .7 : 1,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: Space.inside,
              children: [
                Words.rich(
                  TextSpan(
                    children: [
                      Said.spanOf(matter.item.headline, style),
                      const TextSpan(text: '\u00a0'),
                      WidgetSpan(
                        alignment: PlaceholderAlignment.middle,
                        child: GlyphIcon(Glyph.go, size: 20, color: onTint),
                      ),
                    ],
                  ),
                  style,
                  color: palette.text,
                ),
                if (holds != null) Words(holds, TypeStyle.meta, color: palette.text),
                if ([?matter.item.project, ?Frame.of(context).nameOf(matter.mac)] case final where
                    when where.isNotEmpty)
                  Words(where.join(' · '), TypeStyle.meta, color: palette.faint),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

/// Where the first one comes while the lists are read.
class LeadSkeleton extends StatelessWidget {
  const LeadSkeleton({super.key});

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: Padding(
      padding: Sides.of(context) + const EdgeInsets.only(top: Space.related, bottom: Space.gutter),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: Space.related,
        children: [
          for (final (share, height) in const [(.3, 20.0), (.9, 28.0), (.6, 28.0), (1.0, 52.0), (1.0, 52.0)])
            FractionallySizedBox(
              widthFactor: share,
              child: Container(
                height: height,
                decoration: BoxDecoration(
                  color: Palette.of(context).sunken,
                  borderRadius: BorderRadius.circular(Corner.tag),
                ),
              ),
            ),
        ],
      ),
    ),
  );
}
