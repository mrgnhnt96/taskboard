import 'package:flutter/widgets.dart';

import '../../compose/drafts.dart';
import '../../frame/frame.dart';
import '../../frame/together.dart';
import '../../models/mac.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../store/contents.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import 'project_chooser.dart';

/// Which project a tab's list is about, when there's more than one.
class ProjectFilter extends StatelessWidget {
  const ProjectFilter(this.tab, {super.key, this.onPicked, this.beside});

  final FrameTab tab;
  final VoidCallback? onPicked;

  /// At the other end of its line.
  final Widget? beside;

  @override
  Widget build(BuildContext context) => Following<Project>(
    make: (mac) => mac.projects(),
    comesFirst: ProjectChooser.comesFirst,
    builder: (context, projects) {
      if (projects.hasMore) projects.more().ignore();
      final frame = Frame.of(context), chosen = frame.filterOf(tab), name = chosen?.project ?? 'All projects';
      final filter = projects.rows.length < 2 && chosen == null
          ? null
          : BarPill(name, id: 'filter-project', label: 'Project: $name', onTap: () => _open(frame, chosen));
      if (filter == null && beside == null) return const SizedBox.shrink();
      return Padding(
        padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.related),
        child: SizedBox(
          width: double.infinity,
          child: Wrap(
            alignment: filter == null ? WrapAlignment.end : WrapAlignment.spaceBetween,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: [?filter, ?beside],
          ),
        ),
      );
    },
  );

  void _open(Frame frame, Spot? chosen) {
    Haptic.press.play();
    frame.push(
      ProjectsPlace(
        tab,
        chosen: chosen,
        onPick: (spot) {
          frame.keepTo(tab, spot);
          onPicked?.call();
        },
      ),
    );
  }
}

/// What a page says when it has no rows to show: they're on their way, can't be read, or there are none.
Widget nothingIn(
  BuildContext context,
  List<Together> lists, {
  required Spot? project,

  /// What's missing, as in `No goals`.
  required String none,
  required VoidCallback onShowAll,
  required Widget empty,
}) {
  if (lists.any((list) => list.isLoading) || lists.any((list) => list.hasMore)) return const SkeletonRows();
  if (lists.any((list) => list.unreadable.isNotEmpty)) return const SizedBox.shrink();
  if (lists.any((list) => list.isUnknown)) return const QuietBlock('Nothing read yet');
  if (project == null) return empty;
  final only = Frame.of(context).only;
  return Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      QuietBlock('$none in ${project.project}${only == null ? '' : ' on ${only.name}'}'),
      Padding(
        padding: Sides.of(context),
        child: Pill('Show all', id: 'show-all', look: PillLook.raised, isSmall: true, onTap: onShowAll),
      ),
    ],
  );
}

/// A row that says which Mac it's on, as two of them have the same refs.
Widget rowOn(Placed one, Widget row) => Semantics(
  key: ValueKey(one.id),
  identifier: 'mac-${one.mac.id}',
  container: true,
  explicitChildNodes: true,
  child: row,
);
