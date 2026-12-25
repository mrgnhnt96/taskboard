import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';

/// Something that's so now, and at its end a link that changes it.
class FactRow extends StatelessWidget {
  const FactRow(this.title, {super.key, required this.id, this.glyph, this.picture, this.isTop = false, this.lines = const [], this.under, this.link});

  final String title;
  final String id;
  final Glyph? glyph;

  /// Instead of an icon, 40 high.
  final Widget? picture;

  /// The icon and the link stay beside the title, however much is under it. They do with a picture.
  final bool isTop;
  final List<String> lines;

  /// Below the lines.
  final Widget? under;
  final Widget? link;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isLarge = Room.of(context).isLargeText;
    final isTop = this.isTop || picture != null;
    // The link's own padding ends with the row, or lines up with the words.
    Widget? shifted(double by, [double down = 0]) =>
        link == null ? null : Transform.translate(offset: Offset(by, down), child: link);
    return Semantics(
      identifier: id,
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          spacing: Space.item,
          crossAxisAlignment: isTop ? CrossAxisAlignment.start : CrossAxisAlignment.center,
          children: [
            ?picture,
            if (glyph case final glyph?) GlyphIcon(glyph, color: palette.faint),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  MergeSemantics(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Words(title, TypeStyle.strong, color: palette.text),
                        for (final line in lines) Words(line, TypeStyle.meta, color: palette.faint),
                      ],
                    ),
                  ),
                  ?under,
                  if (isLarge) ?shifted(-Space.related),
                ],
              ),
            ),
            if (!isLarge) ?shifted(Space.related, isTop ? (40 - Measure.hit) / 2 : 0),
          ],
        ),
      ),
    );
  }
}
