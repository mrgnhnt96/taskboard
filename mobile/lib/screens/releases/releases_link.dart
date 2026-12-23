import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../parts/press.dart';
import '../../releases/cut.dart';
import '../../releases/cuts.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'releases_page.dart';

/// The way to Releases, at the end of the line of filters on Goals. Quiet until a release fails or is building.
class ReleasesLink extends StatelessWidget {
  const ReleasesLink({super.key});

  @override
  Widget build(BuildContext context) => FollowingCuts(
    builder: (context, cuts) {
      final palette = Palette.of(context), now = cuts.now;
      int count(CutState state) => now.where((one) => one.cut.state == state).length;
      final (state, many) = switch ((count(CutState.failed), count(CutState.building))) {
        (0, 0) => (null, 0),
        (0, final building) => (CutState.building, building),
        (final failed, _) => (CutState.failed, failed),
      };
      final color = palette.shades(state?.tone ?? Tone.idle).color;
      return Press(
        id: 'releases',
        onTap: () => Frame.read(context).push(const ReleasesPlace()),
        scale: .97,
        corner: Measure.hit / 2,
        builder: (_, _) => Container(
          constraints: const BoxConstraints(minHeight: Measure.hit),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: Space.related,
            children: [
              GlyphIcon((state ?? CutState.building).glyph, size: 20, color: state == null ? palette.faint : color),
              Flexible(
                child: Words.rich(
                  TextSpan(
                    text: 'Releases',
                    children: [
                      if (state != null) ...[
                        const TextSpan(text: ' · '),
                        TextSpan(
                          text: '$many ${state.words.toLowerCase()}',
                          style: TextStyle(color: color),
                        ),
                      ],
                    ],
                  ),
                  TypeStyle.metaStrong,
                  color: palette.text,
                  maxLines: 1,
                  most: 22,
                ),
              ),
              GlyphIcon(Glyph.go, size: 16, color: palette.faint),
            ],
          ),
        ),
      );
    },
  );
}

