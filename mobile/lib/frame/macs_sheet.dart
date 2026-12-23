import 'package:flutter/widgets.dart';

import '../parts/buttons.dart';
import '../parts/rows.dart';
import '../parts/sheet.dart';
import '../connect/mac_link.dart';
import '../api/mac_error.dart';
import '../store/mac_store.dart';
import '../screens/macs/macs_page.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import 'frame.dart';
import 'lost.dart';

/// Opens the Macs sheet, and says which Macs the screen is about when there's more than one.
class MacsButton extends StatelessWidget {
  const MacsButton({super.key, this.only, this.choose});

  /// The Mac it says, for a page with a choice of its own. With `choose`.
  final MacStore? only;
  final ValueChanged<MacStore?>? choose;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), isMany = frame.macs.all.length > 1;
    final name = (choose == null ? frame.only : only)?.name ?? 'All Macs';
    final button = BarPill(
      isMany ? name : null,
      id: 'macs',
      glyph: Glyph.mac,
      label: isMany ? 'Macs, $name' : 'Mac',
      onTap: () => openSheet<void>(context, (_) => MacsSheet(only: only, choose: choose)).ignore(),
    );
    return isMany ? button : Transform.translate(offset: const Offset(Space.related, 0), child: button);
  }
}

/// Chooses which Macs the tabs are about, and connects more.
class MacsSheet extends StatelessWidget {
  const MacsSheet({super.key, this.only, this.choose});

  final MacStore? only;

  /// Takes the choice instead of the tabs. Then the sheet is only that.
  final ValueChanged<MacStore?>? choose;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), all = frame.macs.all, isMany = all.length > 1;
    final only = choose == null ? frame.only : this.only;
    void take(MacStore? mac) {
      Haptic.choose.play();
      Navigator.of(context).pop();
      choose == null ? frame.showOnly(mac) : choose!(mac);
    }

    return SheetFrame(
      isMany ? 'Show work from' : 'Mac',
      id: 'macs',
      children: [
        if (isMany)
          Choice('All Macs', id: 'mac-all', glyph: Glyph.needs, isChosen: only == null, onTap: () => take(null)),
        for (final mac in all)
          if (isMany)
            Choice(
              mac.name,
              id: 'mac-${mac.id}',
              glyph: mac.isGone ? Glyph.off : Glyph.mac,
              about: doing(mac),
              isChosen: only == mac,
              onTap: () => take(mac),
            )
          else
            Semantics(
              identifier: 'mac-${mac.id}',
              container: true,
              child: Padding(
                padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
                child: NeededRow(mac.name, glyph: mac.isGone ? Glyph.off : Glyph.mac, how: doing(mac)),
              ),
            ),
        if (choose == null) ...[
          Container(
            height: 1,
            margin: const EdgeInsets.symmetric(vertical: Space.related, horizontal: Space.gutter),
            color: Palette.of(context).divider,
          ),
          Choice(
            'Hours, usage and alerts',
            id: 'macs-page',
            glyph: Glyph.gauge,
            leads: true,
            onTap: () {
              Navigator.of(context).pop();
              frame.push(MacsPlace.of(frame));
            },
          ),
          Choice(
            isMany ? 'Connect a Mac' : 'Connect another Mac',
            id: 'connect',
            glyph: Glyph.plus,
            onTap: frame.connect,
          ),
        ],
      ],
    );
  }

  /// What a Mac is doing, where there's room for one thing.
  static String doing(MacStore mac) {
    if (mac.isGone) return Reading.of(mac).why == WhyNot.away ? 'On another network' : 'Can’t reach it';
    return switch ((mac.state, mac.mac?.running.tasks)) {
      (Connected(), 0) => 'No agents working',
      (Connected(), 1) => '1 agent working',
      (Connected(), final count?) => '$count agents working',
      _ => 'Looking for it',
    };
  }
}
