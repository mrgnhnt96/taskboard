import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'press.dart';

/// Something the owner just did, and the one thing to do about it: take it back, or open it. It stays until it's used
/// or dismissed: there's no time to race.
class Undo {
  const Undo(this.text, {this.verb = 'Undo', this.act});

  final String text;
  final String verb;

  /// Null when it's only said.
  final VoidCallback? act;
}

class UndoBar extends StatelessWidget {
  const UndoBar(this.undo, {super.key, required this.close});

  final Undo undo;
  final VoidCallback close;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Semantics(
      identifier: 'undo',
      container: true,
      explicitChildNodes: true,
      liveRegion: true,
      child: Container(
        constraints: const BoxConstraints(maxWidth: Measure.bar, minHeight: Measure.button),
        padding: const EdgeInsets.only(left: Space.gutter, right: Space.inside),
        decoration: BoxDecoration(color: palette.text, borderRadius: BorderRadius.circular(Corner.control)),
        child: Row(
          children: [
            Expanded(
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: Space.related),
                child: Words(undo.text, TypeStyle.meta, color: palette.surface),
              ),
            ),
            if (undo.act case final act?)
              Press(
                id: 'undo-act',
                corner: Corner.tag,
                ringColor: palette.surface,
                onTap: () {
                  close();
                  act();
                },
                builder: (_, isPressed) => Container(
                  constraints: const BoxConstraints(minHeight: Measure.hit),
                  padding: const EdgeInsets.symmetric(horizontal: Space.item),
                  child: Center(
                    widthFactor: 1,
                    heightFactor: 1,
                    child: Words.rich(
                      TextSpan(
                        text: undo.verb,
                        style: TextStyle(
                          fontWeight: FontWeight.w700,
                          decoration: TextDecoration.underline,
                          decorationColor: palette.surface,
                        ),
                      ),
                      TypeStyle.meta,
                      color: palette.surface.withValues(alpha: isPressed ? .6 : 1),
                    ),
                  ),
                ),
              ),
            Press(
              id: 'undo-dismiss',
              label: 'Dismiss',
              corner: Corner.tag,
              ringColor: palette.surface,
              onTap: close,
              builder: (_, _) => SizedBox.square(
                dimension: Measure.hit,
                child: Center(child: GlyphIcon(Glyph.no, size: 20, color: palette.surface)),
              ),
            ),
          ],
        ),
      ),
    );
  }
}
