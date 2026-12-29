import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../models/needs.dart';
import '../../models/work.dart';
import '../../needs/back.dart';
import '../../needs/closed_list.dart';
import '../../needs/deed.dart';
import '../../needs/draft.dart';
import '../../needs/held.dart';
import '../../needs/matter.dart';
import '../../needs/needs_desk.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../parts/undo_bar.dart';
import '../../store/contents.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import 'bits.dart';
import 'handled_page.dart';
import 'matter_page.dart';
import 'more_rows.dart';
import 'watched.dart';

/// What isn't in the list any more, each folded into a line of its own: answers that go out later, what was put off,
/// to-dos closed today, and what was handled for the owner.
class Shelves extends StatefulWidget {
  const Shelves(this.desk, {super.key, required this.sought});

  final NeedsDesk desk;

  /// What comes back to the list, for VoiceOver to go to.
  final ValueNotifier<String?> sought;

  @override
  State<Shelves> createState() => _ShelvesState();
}

class _ShelvesState extends State<Shelves> {
  final _open = <String>{};

  /// `isStuck`: something in it went wrong, which has to be seen.
  List<Widget> _shelf(
    String id,
    String title, {
    required int count,
    required int rows,
    required IndexedWidgetBuilder row,
    required Glyph glyph,
    bool isStuck = false,
    Future<bool> Function()? more,
  }) {
    final isOpen = isStuck || _open.contains(id);
    return [
      SliverToBoxAdapter(
        child: ShelfRow(
          title,
          id: id,
          count: count,
          glyph: glyph,
          isOpen: isOpen,
          onTap: () => setState(() => isOpen ? _open.remove(id) : _open.add(id)),
        ),
      ),
      if (isOpen) ...[
        SliverList.builder(itemCount: rows, itemBuilder: row),
        if (more != null)
          SliverToBoxAdapter(
            child: MoreRows(more, key: ValueKey('$id $rows'), child: const SkeletonRows(count: 1)),
          ),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), desk = widget.desk;
    final held = desk.held(frame.shown), putOff = desk.putOff, closed = desk.closed.rows;
    final isOneTime = held.every((one) => one.time == held.first.time);
    return SliverPadding(
      padding: const EdgeInsets.only(top: Space.group, bottom: Space.section),
      sliver: SliverMainAxisGroup(
        slivers: [
          if (held.isNotEmpty)
            ..._shelf(
              'held',
              isOneTime ? 'Going out ${held.first.time}' : 'Going out later',
              glyph: Glyph.question,
              count: held.length,
              rows: held.length,
              isStuck: held.any((one) => desk.known(one.mac, one.item.key)?.deed.failure != null),
              row: (context, at) => _held(frame, held[at]),
            ),
          if (putOff.isNotEmpty || desk.later.total > 0)
            ..._shelf(
              'put-off',
              'Put off',
              glyph: Glyph.clock,
              count: putOff.length > desk.later.total ? putOff.length : desk.later.total,
              rows: putOff.length,
              isStuck: putOff.any((matter) => matter.deed.failure != null),
              more: desk.later.hasMore ? desk.later.more : null,
              row: (context, at) => _PutOffRow(putOff[at], onBack: _bringBack),
            ),
          if (closed.isNotEmpty)
            ..._shelf(
              'closed',
              'Closed today',
              glyph: Glyph.no,
              count: closed.length,
              rows: closed.length,
              isStuck: closed.any((entry) => entry.deed.failure != null),
              more: desk.closed.hasMore ? desk.closed.more : null,
              row: (context, at) => _closed(closed[at]),
            ),
          if (desk.handled.total > 0)
            SliverToBoxAdapter(
              child: ShelfRow(
                'Handled for you',
                id: 'handled',
                count: desk.handled.total,
                glyph: Glyph.shield,
                onTap: () => frame.push(HandledPlace()),
              ),
            ),
        ],
      ),
    );
  }

  Widget _held(Frame frame, HeldAnswer held) {
    final matter = widget.desk.known(held.mac, held.item.key);
    return KeptRow(
      key: ValueKey(held.id),
      id: 'held-${held.item.ref ?? held.item.key}',
      mac: held.mac,
      title: Said.plain(held.item.headline),
      about: [held.said, for (final one in held.files) one.name].join(' · '),
      deed: matter?.deed,
      isOff: matter?.isOff ?? false,
      onTap: () => frame.push(MatterPlace(held.mac, held.item.key)),
    );
  }

  Widget _closed(ClosedEntry entry) => KeptRow(
    key: ValueKey(entry.id),
    id: 'closed-${entry.item.ref}',
    mac: entry.mac.id,
    title: entry.item.title,
    about: entry.item.how == ClosedHow.cantDo ? 'An agent is looking for another way' : 'Not needed',
    deed: entry.deed,
    isOff: entry.mac.isGone,
    action: Pill(
      'Reopen',
      id: 'reopen',
      label: 'Reopen: ${entry.item.title}',
      isSmall: true,
      onTap: entry.deed.doing != null || entry.mac.isGone ? null : () => _reopen(entry),
    ),
  );

  void _bringBack(Matter matter) {
    final frame = Frame.read(context), later = matter.item.later;
    matter
        .bringBack(
          then: () {
            widget.sought.value = matter.id;
            if (later == null) return;
            frame.offer(
              Undo('“${Said.plain(matter.item.headline)}” is back in your list', act: () => matter.putOff(later.again).ignore()),
            );
          },
        )
        .ignore();
  }

  void _reopen(ClosedEntry entry) {
    final frame = Frame.read(context), desk = widget.desk;
    entry
        .reopen(
          then: () => frame.offer(
            Undo('“${entry.item.title}” is open again', act: () => desk.closeAgain(entry.item, entry.mac).ignore()),
          ),
        )
        .ignore();
  }
}

/// A line that unfolds, or opens a page.
class ShelfRow extends StatelessWidget {
  const ShelfRow(
    this.title, {
    super.key,
    required this.id,
    required this.count,
    required this.onTap,
    this.glyph,
    this.isOpen,
  });

  final String title;
  final String id;
  final int count;
  final Glyph? glyph;
  final VoidCallback onTap;

  /// Null when it opens a page.
  final bool? isOpen;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: id,
      label: title,
      value: switch (isOpen) {
        null => '$count',
        final isOpen => '$count, ${isOpen ? 'open' : 'closed'}',
      },
      onTap: onTap,
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          children: [
            if (glyph case final glyph?) ...[
              GlyphIcon(glyph, color: palette.faint),
              const SizedBox(width: Space.item),
            ],
            Expanded(child: Words(title, TypeStyle.body, color: palette.text)),
            const SizedBox(width: Space.related),
            Words('$count', TypeStyle.meta, color: palette.faint, isTabular: true),
            const SizedBox(width: Space.item),
            AnimatedRotation(
              turns: isOpen ?? false ? .25 : 0,
              duration: Motion.isStill(context) ? Duration.zero : Motion.press.duration,
              child: GlyphIcon(Glyph.go, size: 16, color: palette.faint),
            ),
          ],
        ),
      ),
    );
  }
}

/// One of what's on a shelf: a page to open, or a button to take it off.
class KeptRow extends StatelessWidget {
  const KeptRow({
    super.key,
    required this.id,
    required this.mac,
    required this.title,
    required this.about,
    this.deed,
    this.isOff = false,
    this.onTap,
    this.action,
  });

  final String id;
  final String mac;
  final String title;
  final String about;
  final Deed? deed;
  final bool isOff;
  final VoidCallback? onTap;
  final Pill? action;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), sides = Sides.of(context), isLarge = Room.of(context).isLargeText;
    final words = Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Words(title, TypeStyle.strong, color: palette.text),
        Words(about, TypeStyle.meta, color: palette.faint),
      ],
    );
    Widget padded(Widget child) => Padding(
      padding: EdgeInsets.fromLTRB(sides.left + Measure.icon + Space.item, Space.related, sides.right, Space.related),
      child: child,
    );
    final row = onTap == null
        ? Semantics(
            identifier: id,
            container: true,
            explicitChildNodes: true,
            child: padded(
              isLarge
                  ? Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: Space.related,
                      children: [words, ?action],
                    )
                  : Row(spacing: Space.item, children: [Expanded(child: words), ?action]),
            ),
          )
        : Press(
            id: id,
            onTap: onTap,
            builder: (_, isPressed) => ColoredBox(
              color: palette.sunken.withValues(alpha: isPressed ? 1 : 0),
              child: padded(
                Row(
                  spacing: Space.item,
                  children: [
                    Expanded(child: words),
                    GlyphIcon(Glyph.go, size: 16, color: palette.faint),
                  ],
                ),
              ),
            ),
          );
    return Semantics(
      identifier: 'mac-$mac',
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          row,
          if (deed case final deed? when deed.failure != null) padded(DeedNotice(deed, isOff: isOff)),
        ],
      ),
    );
  }
}

class _PutOffRow extends StatelessWidget {
  _PutOffRow(this.matter, {required this.onBack}) : super(key: ValueKey(matter.id));

  final Matter matter;
  final void Function(Matter) onBack;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: matter,
    builder: (context, _) => Watched<Goal>(
      matter.mac,
      matter.item.later?.afterGoal,
      read: (mac, ref) => mac.goal(ref),
      builder: (context, goal) => KeptRow(
        id: 'put-off-${matter.item.ref ?? matter.key}',
        mac: matter.mac.id,
        title: Said.plain(matter.item.headline),
        about: matter.item.later?.line(goal?.name) ?? 'Back later',
        deed: matter.deed,
        isOff: matter.isOff,
        action: Pill(
          'Bring back',
          id: 'bring-back',
          label: 'Bring back: ${Said.plain(matter.item.headline)}',
          isSmall: true,
          onTap: matter.isOff ? null : () => onBack(matter),
        ),
      ),
    ),
  );
}
