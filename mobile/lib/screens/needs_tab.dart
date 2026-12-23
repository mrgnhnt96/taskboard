import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../needs/back.dart';
import '../needs/look.dart';
import '../needs/matter.dart';
import '../needs/needs_desk.dart';
import '../parts/rows.dart';
import '../theme/palette.dart';
import 'needs/lead.dart';
import 'needs/needs_row.dart';
import 'needs/shelves.dart';
import 'needs/sought.dart';

/// What waits on the owner: the first of it large, the rest by what it asks for, and what's out of the way below.
class NeedsTab extends StatefulWidget {
  const NeedsTab({super.key});

  @override
  State<NeedsTab> createState() => _NeedsTabState();
}

class _NeedsTabState extends State<NeedsTab> {
  static const _groups = ['Agents waiting', 'Stopped', 'Decide', 'Your to-dos'];

  final _swiped = ValueNotifier<String?>(null);
  final _sought = ValueNotifier<String?>(null);

  /// What the owner is dealing with, and where it is in the list.
  ({String id, int at})? _acted;
  NeedsDesk? _desk;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final frame = Frame.of(context);
    if (!identical(_desk, frame.needsDesk)) {
      _desk?.removeListener(_changed);
      _desk = frame.needsDesk..addListener(_changed);
    }
    frame.needsDesk.follow(frame.shown);
  }

  @override
  void dispose() {
    _desk?.removeListener(_changed);
    _swiped.dispose();
    _sought.dispose();
    super.dispose();
  }

  void _act(Matter matter) =>
      _acted = (id: matter.id, at: _desk!.rows.indexWhere((one) => one.id == matter.id));

  /// Once what was dealt with leaves, VoiceOver goes to what took its place.
  void _changed() {
    final rows = _desk!.rows;
    if (rows.firstOrNull case final lead? when lead.deed.doing != null) _act(lead);
    final acted = _acted;
    if (acted == null || rows.any((one) => one.id == acted.id)) return;
    _acted = null;
    if (rows.isNotEmpty && acted.at >= 0) _sought.value = rows[acted.at.clamp(0, rows.length - 1)].id;
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), desk = frame.needsDesk;
    return ListenableBuilder(
      listenable: desk,
      builder: (context, _) {
        final items = desk.items, rows = desk.rows, lead = rows.firstOrNull;
        final isLoading = lead == null && items.isLoading;
        return PageFrame(
          id: 'needs',
          title: FrameTab.needs.title,
          isMain: true,
          hasTabs: true,
          tone: lead?.tone ?? Tone.plain,
          trailing: const MacsButton(),
          macs: frame.shown,
          refresh: desk.refresh,
          more: items.hasMore ? items.more : null,
          top: frame.topsOf(FrameTab.needs),
          head: lead == null
              ? null
              : Sought(
                  lead.id,
                  key: ValueKey(lead.id),
                  sought: _sought,
                  child: Lead(lead),
                ),
          slivers: [
            ...unreadableIn(items),
            if (isLoading) ...const [
              SliverToBoxAdapter(child: LeadSkeleton()),
              SliverToBoxAdapter(child: SkeletonRows(count: 4)),
            ] else if (lead == null && items.unreadable.isEmpty)
              SliverToBoxAdapter(child: items.isUnknown ? const QuietBlock('Nothing read yet') : _empty(frame)),
            for (final title in _groups)
              if ([
                    for (final matter in rows.skip(1))
                      if (matter.item.kind.group == title) matter,
                  ]
                  case final group when group.isNotEmpty) ...[
                SliverToBoxAdapter(child: GroupHeading(title)),
                SliverList.builder(
                  itemCount: group.length,
                  itemBuilder: (_, at) => Sought(
                    group[at].id,
                    key: ValueKey(group[at].id),
                    sought: _sought,
                    child: NeedsRow(group[at], swiped: _swiped, onLater: () => _act(group[at])),
                  ),
                ),
              ],
            if (items.hasMore) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
            if (!isLoading) Shelves(desk, sought: _sought),
          ],
        );
      },
    );
  }

  Widget _empty(Frame frame) {
    final read = [for (final mac in frame.shown) ?mac.mac];
    final working = read.fold(0, (sum, mac) => sum + mac.running.tasks);
    final starts = [for (final mac in read) ?mac.hours.next].firstOrNull;
    return QuietBlock(
      'No agents are waiting on you',
      text: read.isEmpty
          ? null
          : [
              switch (working) {
                0 => 'None are working.',
                1 => '1 is working.',
                _ => '$working are working.',
              },
              if (starts != null) 'Work hours start again $starts.',
            ].join(' '),
    );
  }
}
