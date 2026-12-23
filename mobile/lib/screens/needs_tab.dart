import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../models/needs.dart';
import '../needs/look.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../theme/palette.dart';
import 'thing_page.dart';

/// What waits on the owner.
class NeedsTab extends StatelessWidget {
  const NeedsTab({super.key});

  /// Urgent first, then what has waited longest.
  static bool _comesFirst(NeedsItem one, NeedsItem other) =>
      one.urgent == other.urgent ? one.at.isBefore(other.at) : one.urgent;

  @override
  Widget build(BuildContext context) => Following<NeedsItem>(
    make: (mac) => mac.needs(),
    comesFirst: _comesFirst,
    builder: (context, items) {
      final frame = Frame.of(context);
      return PageFrame(
        id: 'needs',
        title: FrameTab.needs.title,
        isMain: true,
        hasTabs: true,
        tone: items.rows.firstOrNull?.item.kind.tone ?? Tone.plain,
        trailing: const MacsButton(),
        macs: frame.shown,
        refresh: items.refresh,
        more: items.hasMore ? items.more : null,
        top: frame.topsOf(FrameTab.needs),
        slivers: rowsOf(
          items,
          empty: const QuietBlock('No agents are waiting on you'),
          row: (one) {
            final item = one.item, kind = item.kind;
            return ItemRow(
              id: '${kind == NeedsKind.unknown ? 'alert' : kind.name}-${item.ref ?? item.key}',
              glyph: kind.glyph,
              tone: kind.tone,
              title: item.title,
              about: About(kind.words, tone: kind.tone, rest: item.goal?.name),
              where: [?item.project, ?frame.nameOf(one.mac)].join(' · '),
              onTap: () => frame.push(
                ThingPlace(
                  one.mac,
                  tab: FrameTab.needs,
                  id: 'need',
                  title: item.title,
                  state: kind.words,
                  glyph: kind.glyph,
                  tone: kind.tone,
                  ref: item.ref,
                  project: item.project,
                ),
              ),
            );
          },
        ),
      );
    },
  );
}
