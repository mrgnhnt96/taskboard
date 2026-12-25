import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../macs/mac_words.dart';
import '../../store/mac_face.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// The picture the owner gave a Mac, or a laptop while it has none. VoiceOver skips it: the Mac's name is beside it.
class MacPic extends StatelessWidget {
  const MacPic(this.picture, {super.key, this.size = 40, this.photo, this.badge, this.emojiSize, this.palette, this.isRaised = false});

  final MacPicture? picture;
  final double size;

  /// Shown instead of the picture's file: one that isn't kept yet.
  final Uint8List? photo;

  /// On its corner: the state of the Mac.
  final Widget? badge;
  final double? emojiSize;

  /// Not the one of the screen it's on.
  final Palette? palette;

  /// It's on a sheet, so the badge's edge is the sheet's.
  final bool isRaised;

  /// The picture of a connected Mac, marked while it can't be reached.
  static Widget of(BuildContext context, MacStore mac, {double size = 40, bool isRaised = false}) => MacPic(
    mac.picture,
    size: size,
    isRaised: isRaised,
    badge: mac.isGone
        ? GlyphIcon(Glyph.off, size: 16, color: Palette.of(context).shades(mac.isElsewhere ? Tone.idle : Tone.failed).color)
        : null,
  );

  @override
  Widget build(BuildContext context) {
    final palette = this.palette ?? Palette.of(context);
    final tile = Container(
      width: size,
      height: size,
      clipBehavior: Clip.antiAlias,
      alignment: Alignment.center,
      decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(size / 4)),
      // Named, so the design check doesn't take an emoji for the words of its row.
      child: Semantics(identifier: 'mac-picture', child: _inside(context, palette)),
    );
    return ExcludeSemantics(
      child: badge == null
          ? tile
          : Stack(
              clipBehavior: Clip.none,
              children: [
                tile,
                Positioned(
                  right: -6,
                  bottom: -6,
                  child: Container(
                    width: 20,
                    height: 20,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(color: isRaised ? palette.raised : palette.surface, shape: BoxShape.circle),
                    child: badge,
                  ),
                ),
              ],
            ),
    );
  }

  Widget _inside(BuildContext context, Palette palette) {
    final laptop = GlyphIcon(Glyph.mac, size: size * .6, color: palette.faint);
    Widget photoOf(ImageProvider image) => Image(
      image: ResizeImage(image, width: (size * MediaQuery.devicePixelRatioOf(context)).round()),
      width: size,
      height: size,
      fit: BoxFit.cover,
      gaplessPlayback: true,
      errorBuilder: (_, _, _) => laptop,
    );
    if (photo case final photo?) return photoOf(MemoryImage(photo));
    return switch (picture) {
      // The tile stays as large with large letters, and so does what's on it.
      EmojiPicture(:final emoji) => Text(
        emoji,
        style: TypeStyle.body.style.copyWith(fontSize: emojiSize ?? size * .58, height: 1),
        textScaler: TextScaler.noScaling,
      ),
      PhotoPicture(:final file) => photoOf(FileImage(File(Frame.read(context).macs.world.shared.path(file)))),
      null => laptop,
    };
  }
}
