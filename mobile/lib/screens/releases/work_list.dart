import 'package:flutter/widgets.dart';

import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../releases/release_contents.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// What went into a release, under the goals it was for. The first few, until the owner asks for the rest.
class WorkList extends StatelessWidget {
  const WorkList(this.contents, {super.key});

  final ReleaseContents contents;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: contents,
    builder: (context, _) {
      final palette = Palette.of(context), list = contents.list;
      if (!list.isLoaded) {
        if (!list.isUnreadable) return const SkeletonRows(count: 2);
        return LinkWords('Try again', id: 'work-again', isFlush: true, onTap: () => contents.refresh().ignore());
      }
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final (place, group) in contents.groups.indexed)
            Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                if (place > 0) const SizedBox(height: Space.gutter),
                Semantics(
                  header: true,
                  identifier: 'work-of-${group.goal ?? 'none'}',
                  child: Words(contents.titleOf(group), TypeStyle.metaStrong, color: palette.faint),
                ),
                for (final work in group.work)
                  Semantics(
                    identifier: 'work-${work.ref}',
                    child: Padding(
                      padding: const EdgeInsets.symmetric(vertical: Space.inside),
                      child: Words(work.title, TypeStyle.body, color: palette.prose),
                    ),
                  ),
              ],
            ),
          if (contents.isMore)
            LinkWords(
              'Show all ${list.total}',
              id: 'show-all-work',
              isFlush: true,
              onTap: () => contents.showAll().ignore(),
            )
          else if (contents.isAll && list.hasMore && !list.isLoadingMore)
            LinkWords('Show more', id: 'show-more-work', isFlush: true, onTap: () => contents.showAll().ignore()),
        ],
      );
    },
  );
}
