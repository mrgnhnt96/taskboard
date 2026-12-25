import 'package:flutter/widgets.dart';

import '../native/phone.dart';
import '../parts/buttons.dart';
import '../parts/notice.dart';
import '../parts/rows.dart';
import '../store/mac_store.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import 'frame.dart';
import 'lost.dart';
import 'reach_sheet.dart';

/// Says which of `macs` can't be reached, above what was last read from them.
class LostBanner extends StatelessWidget {
  const LostBanner(this.macs, {super.key, this.on, this.offersTailscale = true});

  final List<MacStore> macs;

  /// The tone of the header it's in. Without one it's a plain line of the page.
  final Tone? on;
  final bool offersTailscale;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context);
    final lost = frame.lostOf(macs, offersTailscale: offersTailscale ? null : false);
    if (lost.isEmpty) return const SizedBox.shrink();
    return Padding(
      padding: Sides.of(context) +
          (on == null ? const EdgeInsets.only(top: Space.related) : const EdgeInsets.only(bottom: Space.related)),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.related,
        children: [
          for (final one in lost)
            Notice(
              one.words,
              id: 'lost',
              tone: on == null && one.way is! SetUpTailscale ? Tone.failed : one.tone,
              on: on,
              isStacked: one.way is SetUpTailscale,
              actions: [
                ...switch (one.way) {
                  TryAgain(:final macs) => [
                    LinkWords(
                      one.isTrying ? 'Trying…' : 'Try again',
                      id: 'lost-again',
                      onTap: one.isTrying ? null : () => frame.tryAgain(macs),
                    ),
                  ],
                  OpenSettings() => [
                    LinkWords('Open Settings', id: 'lost-settings', onTap: () => Phone.open(Phone.settings)),
                  ],
                  SetUpTailscale() => [
                    LinkWords('Set up Tailscale', id: 'lost-tailscale', onTap: () => ReachSheet.open(context)),
                    LinkWords('Not now', id: 'lost-not-now', onTap: frame.tailscaleWasOffered),
                  ],
                  ConnectAgain(:final name) => [
                    LinkWords('Connect again', id: 'lost-connect', onTap: () => frame.connect(again: name)),
                  ],
                  NoWay() => const [],
                },
              ],
            ),
        ],
      ),
    );
  }
}
