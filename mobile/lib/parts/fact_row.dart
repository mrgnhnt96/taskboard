import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';

/// Something that's so now, and at its end a link that changes it.
class FactRow extends StatelessWidget {
  const FactRow(this.title, {super.key, required this.id, required this.glyph, this.lines = const [], this.link});

  final String title;
  final String id;
  final Glyph glyph;
  final List<String> lines;
  final Widget? link;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isLarge = Room.of(context).isLargeText;
    // The link's own padding ends with the row, or lines up with the words.
    Widget? shifted(double by) =>
        link == null ? null : Transform.translate(offset: Offset(by, 0), child: link);
    return Semantics(
      identifier: id,
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(glyph, color: palette.faint),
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
                  if (isLarge) ?shifted(-Space.related),
                ],
              ),
            ),
            if (!isLarge) ?shifted(Space.related),
          ],
        ),
      ),
    );
  }
}
