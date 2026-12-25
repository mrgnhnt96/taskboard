import 'package:flutter/widgets.dart';

import '../native/phone.dart';
import '../parts/buttons.dart';
import '../parts/rows.dart';
import '../parts/sheet.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'frame.dart';
import 'lost.dart';

/// How to reach a Mac from anywhere. It's never needed on the Mac's own network.
class ReachSheet extends StatelessWidget {
  const ReachSheet({super.key, this.mac, this.over});

  static const _store = 'https://apps.apple.com/app/tailscale/id1470499037';

  /// The one Mac it's about. Null for all of them.
  final MacStore? mac;

  /// Returns to the sheet it took the place of.
  final VoidCallback? over;

  /// Opening it counts as having been offered it.
  static void open(BuildContext context, {MacStore? mac}) {
    openSheet<void>(context, (_) => ReachSheet(mac: mac)).ignore();
    Frame.read(context).tailscaleWasOffered();
  }

  String get _whereElse => switch (mac) {
    null => 'On each Mac, next time you’re there',
    final mac when mac.isGone => 'On ${mac.name}, next time you’re there',
    final mac => 'On ${mac.name}',
  };

  @override
  Widget build(BuildContext context) => SheetFrame(
    'From other networks',
    id: 'reach',
    over: over,
    isHeard: over != null,
    children: [
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Words(
              'Tailscale is a private network app. With it on this iPhone and on a Mac, the two can connect from anywhere.',
              TypeStyle.body,
              color: Palette.of(context).prose,
            ),
            const SizedBox(height: Space.gutter),
            const NeededRow('On this iPhone', glyph: Glyph.phone, how: 'Install Tailscale and sign in.'),
            NeededRow(
              _whereElse,
              glyph: Glyph.mac,
              how: 'Install it and sign in to the same account. You won’t need to scan the code again.',
            ),
            const SizedBox(height: Space.gutter),
            Pill('Get Tailscale', id: 'get-tailscale', look: PillLook.main, onTap: () => Phone.open(_store)),
          ],
        ),
      ),
    ],
  );
}
