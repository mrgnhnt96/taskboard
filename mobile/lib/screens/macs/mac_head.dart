import 'package:flutter/widgets.dart';

import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'mac_pic.dart';

/// Which Mac a page is about: its picture and its name, and what it calls itself when that's something else.
class MacHead extends StatelessWidget {
  const MacHead(this.mac, {super.key, this.state, required this.tone, this.about, required this.onPicture});

  final MacStore mac;

  /// Why it can't be reached.
  final String? state;
  final Tone tone;
  final String? about;
  final VoidCallback onPicture;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), tint = palette.shades(tone).onTint;
    return Padding(
      padding: Sides.of(context) + const EdgeInsets.only(top: Space.related, bottom: Space.gutter),
      child: Row(
        spacing: Space.gutter,
        children: [
          Press(
            id: 'picture',
            label: 'Change its picture',
            onTap: onPicture,
            scale: .97,
            corner: Corner.control,
            builder: (_, _) => MacPic(mac.picture, size: 64),
          ),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (state case final state?)
                  Padding(
                    padding: const EdgeInsets.only(bottom: Space.inside),
                    child: MergeSemantics(
                      child: Semantics(
                        identifier: 'state',
                        container: true,
                        child: Row(
                          mainAxisSize: MainAxisSize.min,
                          spacing: Space.related,
                          children: [
                            GlyphIcon(Glyph.off, size: 20, color: tint),
                            Flexible(child: Words(state, TypeStyle.metaStrong, color: tint)),
                          ],
                        ),
                      ),
                    ),
                  ),
                Semantics(
                  identifier: 'title',
                  container: true,
                  header: true,
                  namesRoute: true,
                  child: Words(mac.name, TypeStyle.headline, color: palette.text),
                ),
                if (mac.name != mac.ownName) _line('own-name', mac.ownName, palette),
                if (about case final about?) _line('about', about, palette),
              ],
            ),
          ),
        ],
      ),
    );
  }

  Widget _line(String id, String words, Palette palette) => Semantics(
    identifier: id,
    container: true,
    child: Words(words, TypeStyle.meta, color: palette.faint),
  );
}
