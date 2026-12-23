import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/together.dart';
import '../../models/mac.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../store/contents.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';

/// Which project a list is about, when there's more than one.
class ProjectFilter extends StatelessWidget {
  const ProjectFilter(this.project, {super.key, required this.onPick, this.beside});

  /// Null for all of them.
  final String? project;
  final ValueSetter<String?> onPick;

  /// At the other end of its line.
  final Widget? beside;

  static bool _comesFirst(Project one, Project other) => one.name.compareTo(other.name) < 0;

  @override
  Widget build(BuildContext context) => Following<Project>(
    make: (mac) => mac.projects(),
    comesFirst: _comesFirst,
    builder: (context, projects) {
      if (projects.hasMore) projects.more().ignore();
      final names = {for (final one in projects.rows) one.item.name, ?project}.toList()..sort();
      final filter = names.length < 2
          ? null
          : BarPill(
              project ?? 'All projects',
              id: 'filter-project',
              label: 'Project: ${project ?? 'All projects'}',
              onTap: () => _open(context, names),
            );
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

  void _open(BuildContext context, List<String> names) {
    Haptic.press.play();
    openSheet<void>(
      context,
      (context) => SheetFrame(
        'Show project',
        id: 'project',
        children: [
          for (final name in [null, ...names])
            Choice(
              name ?? 'All projects',
              id: name == null ? 'project-all' : 'project-$name',
              isChosen: name == project,
              onTap: () {
                Haptic.choose.play();
                Navigator.pop(context);
                onPick(name);
              },
            ),
        ],
      ),
    ).ignore();
  }
}

/// What a page says when it has no rows to show: they're on their way, can't be read, or there are none.
Widget nothingIn(
  BuildContext context,
  List<Together> lists, {
  required String? project,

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
      QuietBlock('$none in $project${only == null ? '' : ' on ${only.name}'}'),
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
