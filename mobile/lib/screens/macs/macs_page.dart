import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../macs/mac_words.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../store/mac_face.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../frame/lost.dart';
import '../work/two_columns.dart';
import 'mac_page.dart';
import 'mac_pic.dart';

/// Every connected Mac: how it's reached, and what it's doing.
class MacsPlace extends Place {
  const MacsPlace();

  /// The list, or the Mac itself when there's only one.
  static Place of(Frame frame) => switch (frame.macs.all) {
    [final only] => MacPlace(only.id),
    _ => const MacsPlace(),
  };

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => const _MacsPage();
}

class _MacsPage extends StatelessWidget {
  const _MacsPage();

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), macs = frame.macs.all;
    List<Widget> rows(bool Function(int) isHere) => [
      for (final (place, mac) in macs.indexed)
        if (isHere(place)) _MacRow(mac),
    ];
    return PageFrame(
      id: 'macs',
      title: 'Macs',
      leave: Leave.back,
      macs: macs,
      head: const PageHead(title: 'Macs'),
      refresh: () async {
        frame.tryAgain([for (final mac in macs) mac.id]);
        await Future.wait([for (final mac in macs) if (!mac.isGone) mac.look()]);
      },
      actions: [
        Pill(
          macs.length > 1 ? 'Connect a Mac' : 'Connect another Mac',
          id: 'connect',
          glyph: Glyph.plus,
          onTap: frame.connect,
        ),
      ],
      slivers: [
        SliverToBoxAdapter(
          child: macs.length < 2
              ? Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: rows((_) => true))
              : TwoColumns(first: rows((place) => place < (macs.length + 1) ~/ 2), second: rows((place) => place >= (macs.length + 1) ~/ 2)),
        ),
      ],
    );
  }
}

class _MacRow extends StatelessWidget {
  const _MacRow(this.mac);

  final MacStore mac;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isDown = mac.isGone, about = isDown ? null : mac.mac;
    final tone = isDown && !mac.isElsewhere ? Tone.failed : Tone.idle;
    final hasNamesake = Frame.of(context).macs.namesBeside(mac).any((other) => MacFace.isSame(other, mac.name));
    return ItemRow(
      id: 'mac-${mac.id}',
      glyph: isDown ? Glyph.off : Glyph.mac,
      tone: tone,
      picture: MacPic(
        mac.picture,
        badge: isDown ? GlyphIcon(Glyph.off, size: 16, color: palette.shades(tone).color) : null,
      ),
      title: mac.name,
      about: About(null, rest: mac.how),
      where: hasNamesake && mac.ownName != mac.name ? mac.ownName : null,
      under: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          if (about?.work case final work?) Words(work, TypeStyle.meta, color: palette.faint),
          if (about?.hotUsage case final hot?) Words(hot, TypeStyle.meta, color: palette.failed.color),
        ],
      ),
      onTap: () => Frame.read(context).push(MacPlace(mac.id)),
    );
  }
}
