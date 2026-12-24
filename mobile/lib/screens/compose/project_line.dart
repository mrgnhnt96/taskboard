import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../frame/frame.dart';
import '../../frame/new_menu.dart';
import '../../parts/press.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Where it goes, at the top of the page, and why that can't be.
class ProjectLine extends StatelessWidget {
  const ProjectLine(this.composer, {super.key, required this.onTap});

  static const _most = 22.0;

  final Composer composer;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context), home = composer.home;
    final whyNot = home == null ? null : composer.whyNot(home);
    final only = home != null && composer.thing == NewThing.task && !home.canRun
        ? 'No checkout on ${home.mac.name}, so it can only be saved'
        : null;
    final name = home?.project ?? 'None', why = whyNot ?? only;
    final mac = home == null ? null : Frame.of(context).nameOf(home.mac);
    final failed = whyNot == null ? null : palette.failed.color;
    return Press(
      id: 'project',
      label: 'Project: $name${why != null
          ? '. $why'
          : mac != null
          ? ' on $mac'
          : ''}',
      onTap: onTap,
      corner: Corner.control,
      builder: (_, isPressed) => Container(
        constraints: BoxConstraints(minHeight: room.isShort && !room.isLargeText ? Measure.hit : Measure.button),
        padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.inside),
        decoration: BoxDecoration(
          color: isPressed ? palette.divider : palette.sunken,
          borderRadius: BorderRadius.circular(Corner.control),
        ),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(Glyph.folder, color: failed ?? palette.faint),
            Expanded(
              child: Wrap(
                spacing: Space.related,
                crossAxisAlignment: WrapCrossAlignment.center,
                children: [
                  Words(name, TypeStyle.strong, color: palette.text, maxLines: room.isLargeText ? 2 : null, most: _most),
                  if (why ?? mac case final about?)
                    Words(
                      about,
                      whyNot == null ? TypeStyle.meta : TypeStyle.metaStrong,
                      color: failed ?? palette.faint,
                      most: _most,
                    ),
                ],
              ),
            ),
            GlyphIcon(Glyph.down, size: 16, color: palette.faint),
          ],
        ),
      ),
    );
  }
}
