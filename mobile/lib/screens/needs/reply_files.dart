import 'package:flutter/widgets.dart';

import '../../compose/attaching.dart';
import '../../compose/picker.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../compose/attachments.dart';

/// The pictures and files that go with a reply, and adding to them. Nothing where its Mac takes none.
class ReplyFiles extends StatelessWidget {
  const ReplyFiles(this.matter, {super.key, this.padding = EdgeInsets.zero, this.hasButton = true});

  final Matter matter;
  final EdgeInsets padding;

  /// False where the button is somewhere else.
  final bool hasButton;

  /// Whether there's anything of it.
  static bool isIn(Matter matter, {bool hasButton = true}) =>
      matter.outcome == null &&
      (matter.attached.isNotEmpty || matter.attachNote != null || hasButton && matter.canAttach);

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: matter,
    builder: (context, _) {
      if (!isIn(matter, hasButton: hasButton)) return const SizedBox.shrink();
      return Padding(
        padding: padding,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.related,
          children: [
            if (matter.attached.isNotEmpty || matter.attachNote != null)
              Attachments(matter, padding: EdgeInsets.zero, onPick: (from) => _pick(context, matter, from).ignore()),
            if (hasButton && matter.canAttach)
              Pill(
                'Attach',
                id: 'attach',
                glyph: Glyph.clip,
                isSmall: true,
                onTap: matter.isOff ? null : () => attachTo(context, matter).ignore(),
              ),
          ],
        ),
      );
    },
  );
}

/// Asks where something to attach comes from, and adds it.
Future<void> attachTo(BuildContext context, Attaching reply) async {
  if (!reply.checkRoom()) return;
  await reply.lookAtCopied();
  if (!context.mounted) return;
  final from = await openSheet<PickFrom>(context, (_) => AttachSheet(reply));
  if (from != null && context.mounted) await _pick(context, reply, from);
}

Future<void> _pick(BuildContext context, Attaching reply, PickFrom from) async {
  final before = reply.attached.length;
  await reply.attach(from);
  if (context.mounted) announceAttached(context, reply.attached.skip(before));
}
