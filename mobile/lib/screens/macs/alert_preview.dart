import 'dart:typed_data';

import 'package:flutter/widgets.dart';

import '../../store/mac_face.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'mac_pic.dart';

/// How a Mac's notifications look on the lock screen. iOS draws the real ones.
class AlertPreview extends StatelessWidget {
  const AlertPreview({super.key, required this.name, required this.picture, this.photo});

  /// Null when a notification doesn't name the Mac.
  final String? name;
  final MacPicture? picture;
  final Uint8List? photo;

  static const _title = 'Question', _at = 'now', _project = 'webapp', _said = 'Which page should it link from?';

  @override
  Widget build(BuildContext context) {
    final from = [?name, _project].join(' · ');
    return Semantics(
      identifier: 'preview',
      container: true,
      image: true,
      label: 'Preview: $_title, $_at, $from, $_said',
      excludeSemantics: true,
      child: Container(
        padding: const EdgeInsets.all(Space.item),
        decoration: BoxDecoration(
          color: Color.lerp(Palette.media, Palette.onMedia, .14),
          borderRadius: BorderRadius.circular(Corner.sheet),
        ),
        child: Row(
          spacing: Space.item,
          children: [
            const Align(alignment: Alignment.topCenter, widthFactor: 1, heightFactor: 1, child: _AppMark()),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  const Row(
                    spacing: Space.related,
                    children: [
                      Expanded(child: Words(_title, TypeStyle.noticeBold, color: Palette.onMedia)),
                      Words(_at, TypeStyle.notice, color: Palette.onMedia),
                    ],
                  ),
                  Words(
                    from,
                    TypeStyle.noticeBold,
                    color: Palette.onMedia,
                    maxLines: Room.of(context).isLargeText ? null : 1,
                  ),
                  const Words(_said, TypeStyle.notice, color: Palette.onMedia),
                ],
              ),
            ),
            if (picture != null) MacPic(picture, photo: photo, emojiSize: 28, palette: Palette.light),
          ],
        ),
      ),
    );
  }
}

/// The app's icon.
class _AppMark extends StatelessWidget {
  const _AppMark();

  @override
  Widget build(BuildContext context) {
    Widget bar(Color color, double height) => Expanded(child: SizedBox(height: height, child: ColoredBox(color: color)));
    return Container(
      width: 36,
      height: 36,
      padding: const EdgeInsets.all(6),
      decoration: BoxDecoration(color: Palette.onMedia, borderRadius: BorderRadius.circular(Corner.tag)),
      child: Row(
        spacing: 2,
        children: [
          bar(Palette.light.done.color, 4),
          bar(Palette.light.needs.color, 16),
          bar(Palette.light.primary, 4),
        ],
      ),
    );
  }
}
