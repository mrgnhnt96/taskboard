import 'package:flutter/widgets.dart' hide Row;

import '../models/json.dart';
import '../parts/buttons.dart';
import '../parts/notice.dart';
import '../parts/rows.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import 'together.dart';

/// The rows of a list, made as they come on the screen, or what it says when it has none.
List<Widget> rowsOf<T extends Row>(
  Together<T> list, {
  required Widget Function(Placed<T> one) row,
  required Widget empty,
}) => [
  ...unreadableIn(list),
  if (list.rows case final rows when rows.isNotEmpty) ...[
    SliverList.builder(
      itemCount: rows.length,
      // Two Macs have the same refs, so a row says whose it is.
      itemBuilder: (_, place) => Semantics(
        key: ValueKey(rows[place].id),
        identifier: 'mac-${rows[place].mac.id}',
        container: true,
        explicitChildNodes: true,
        child: row(rows[place]),
      ),
    ),
    if (list.hasMore) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
  ] else if (list.isLoading)
    const SliverToBoxAdapter(child: SkeletonRows())
  else if (list.unreadable.isEmpty)
    // A Mac that can't be reached never said what it has.
    SliverToBoxAdapter(child: list.isUnknown ? const QuietBlock('Nothing read yet') : empty),
];

/// Says which Macs answered with something this app can't read.
List<Widget> unreadableIn(Together list) => [
  for (final mac in list.unreadable)
    SliverToBoxAdapter(
      child: Builder(
        builder: (context) => Padding(
          padding: Sides.of(context) + const EdgeInsets.only(top: Space.gutter),
          child: Notice(
            'The list on ${mac.name} can’t be read.',
            id: 'unreadable',
            tone: Tone.failed,
            actions: [LinkWords('Try again', id: 'unreadable-again', onTap: () => list.refresh().ignore())],
          ),
        ),
      ),
    ),
];
