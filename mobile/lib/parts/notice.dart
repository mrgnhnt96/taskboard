import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';

/// Something the owner should know about this screen, and what they can do about it.
class Notice extends StatelessWidget {
  const Notice(
    this.words, {
    super.key,
    required this.id,
    required this.tone,
    this.glyph = Glyph.off,
    this.actions = const [],
    this.isStacked = false,
    this.on,
  });

  final String words;
  final String id;
  final Tone tone;
  final Glyph glyph;
  final List<Widget> actions;

  /// The actions go under the words even when there's room beside them.
  final bool isStacked;

  /// The tone of the header it's a banner in. Without one it has no box of its own.
  final Tone? on;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    final isStacked = this.isStacked || Room.of(context).isLargeText;
    final text = Words(words, TypeStyle.meta, color: palette.text);
    final notice = Row(
      crossAxisAlignment: isStacked ? CrossAxisAlignment.start : CrossAxisAlignment.center,
      children: [
        GlyphIcon(glyph, color: palette.shades(tone).color, line: isStacked ? TypeStyle.meta : null),
        const SizedBox(width: Space.item),
        Expanded(
          child: !isStacked || actions.isEmpty
              ? text
              : Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    text,
                    // The links' own padding lines them up with the words.
                    Transform.translate(
                      offset: const Offset(-Space.related, 0),
                      child: Wrap(spacing: Space.related, children: actions),
                    ),
                  ],
                ),
        ),
        if (!isStacked) ...actions,
      ],
    );
    return Semantics(
      identifier: id,
      container: true,
      explicitChildNodes: true,
      liveRegion: true,
      child: on == null
          ? notice
          : Container(
              padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.related),
              decoration: BoxDecoration(
                color: on == Tone.plain ? palette.sunken : palette.raised.withValues(alpha: .72),
                borderRadius: BorderRadius.circular(Corner.control),
              ),
              child: notice,
            ),
    );
  }
}
