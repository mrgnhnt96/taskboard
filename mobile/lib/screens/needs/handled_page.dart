
import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart' hide Row;
import 'package:flutter/widgets.dart' as widgets show Row;

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../frame/refs.dart';
import '../../frame/times.dart';
import '../../needs/handled_list.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import 'bits.dart';
import 'more_rows.dart';

/// The questions the board answered today instead of the owner, and taking an answer back.
class HandledPlace extends Place {
  @override
  FrameTab get tab => FrameTab.needs;

  @override
  Widget page(BuildContext context) => const _HandledPage();
}

class _HandledPage extends StatelessWidget {
  const _HandledPage();

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), handled = frame.needsDesk.handled;
    return ListenableBuilder(
      listenable: handled,
      builder: (context, _) {
        final rows = handled.rows;
        return PageFrame(
          id: 'handled',
          title: 'Handled for you',
          leave: Leave.back,
          leaveLabel: FrameTab.needs.title,
          macs: frame.shown,
          refresh: handled.refresh,
          head: const PageHead(title: 'Handled for you'),
          slivers: [
            if (rows.isEmpty)
              SliverToBoxAdapter(
                child: handled.isLoading
                    ? const SkeletonRows(count: 4)
                    : QuietBlock(handled.isUnknown ? 'Nothing read yet' : 'Every question came to you today'),
              ),
            SliverList.separated(
              itemCount: rows.length,
              itemBuilder: (_, at) => _HandledRow(rows[at], key: ValueKey(rows[at].id)),
              separatorBuilder: (context, _) => Container(height: 1, color: Palette.of(context).divider),
            ),
            if (handled.hasMore)
              SliverToBoxAdapter(
                child: MoreRows(handled.more, key: ValueKey(rows.length), child: const SkeletonRows(count: 2)),
              ),
          ],
        );
      },
    );
  }
}

class _HandledRow extends StatelessWidget {
  const _HandledRow(this.entry, {super.key});

  final HandledEntry entry;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([entry.deed, entry.mac]),
    builder: (context, _) {
      final palette = Palette.of(context), item = entry.item;
      final title = item.title ?? item.text, needs = palette.shades(Tone.needs).color;
      final isOff = entry.mac.isGone || entry.deed.doing != null;
      return Semantics(
        identifier: 'mac-${entry.mac.id}',
        container: true,
        explicitChildNodes: true,
        child: RefsOn(
          entry.mac.id,
          child: Padding(
            padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.item),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              spacing: Space.related,
              children: [
                Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Words(title, TypeStyle.strong, color: palette.text),
                    Words(
                      [timeWords(item.at, now: clock.now()), ?item.project, entry.mac.name].join(' · '),
                      TypeStyle.meta,
                      color: palette.faint,
                    ),
                  ],
                ),
                _Marked(
                  glyph: Glyph.tick,
                  color: palette.shades(Tone.done).color,
                  children: [
                    Said(item.title == null ? item.why ?? '' : item.text, TypeStyle.strong, color: palette.text),
                    if (item.why case final why? when item.title != null && !why.isBlank)
                      Said(why, TypeStyle.meta, color: palette.prose),
                  ],
                ),
                if (entry.isPulled)
                  Semantics(
                    identifier: 'pulled',
                    container: true,
                    liveRegion: true,
                    child: _Marked(
                      glyph: Glyph.again,
                      color: needs,
                      children: [Words('Asked again, now in Needs me', TypeStyle.strong, color: needs)],
                    ),
                  )
                else if (item.canPull)
                  Pill(
                    'Pull back',
                    id: 'pull-back',
                    label: 'Pull back the answer to: $title',
                    isSmall: true,
                    onTap: isOff ? null : entry.pullBack,
                  ),
                if (entry.deed.failure != null) DeedNotice(entry.deed, isOff: entry.mac.isGone),
              ],
            ),
          ),
        ),
      );
    },
  );
}

class _Marked extends StatelessWidget {
  const _Marked({required this.glyph, required this.color, required this.children});

  final Glyph glyph;
  final Color color;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) => widgets.Row(
    crossAxisAlignment: CrossAxisAlignment.start,
    spacing: Space.related,
    children: [
      GlyphIcon(glyph, size: 20, color: color, line: TypeStyle.strong),
      Expanded(
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: children),
      ),
    ],
  );
}
