import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../frame/new_menu.dart';
import '../../models/later.dart';
import '../../parts/buttons.dart';
import '../../parts/option_row.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';

/// Where it goes, and what happens to it after that.
class ComposeOptions extends StatelessWidget {
  const ComposeOptions(this.composer, {super.key, required this.onProject});

  final Composer composer;
  final VoidCallback onProject;

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), thing = composer.thing;
    final rows = [
      if (thing == NewThing.backlog) _Kinds(composer.writing.kind, onChosen: composer.setKind),
      OptionRow(
        glyph: Glyph.folder,
        label: 'Project',
        id: 'project',
        value: composer.home?.project ?? 'None',
        onTap: onProject,
      ),
      if (thing == NewThing.goal)
        OptionRow(
          glyph: Glyph.face,
          label: 'Run it as soon as it’s planned',
          id: 'runs',
          isOn: composer.writing.runs,
          onTap: () => composer.setRuns(!composer.writing.runs),
        ),
      if (thing == NewThing.idea)
        OptionRow(
          glyph: Glyph.search,
          label: 'Research it first',
          id: 'digs',
          isOn: composer.writing.digs,
          onTap: () => composer.setDigs(!composer.writing.digs),
        ),
    ];
    if (room.isShort && !room.isLargeText && rows.length > 1) {
      return Row(
        children: [
          for (final (place, row) in rows.indexed) Sides.column(context, isFirst: place == 0, child: row),
        ],
      );
    }
    return Padding(
      padding: EdgeInsets.symmetric(vertical: room.isShort ? 0 : Space.related),
      child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: rows),
    );
  }
}

class _Kinds extends StatelessWidget {
  const _Kinds(this.kind, {required this.onChosen});

  final IssueKind kind;
  final ValueChanged<IssueKind> onChosen;

  static const _names = {
    IssueKind.bug: 'Bug',
    IssueKind.gap: 'Gap',
    IssueKind.follow: 'Follow-up',
    IssueKind.clean: 'Clean-up',
  };

  @override
  Widget build(BuildContext context) => Padding(
    padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
    child: Wrap(
      spacing: Space.related,
      runSpacing: Space.related,
      children: [
        for (final MapEntry(key: one, value: name) in _names.entries)
          ChoiceChip(name, id: 'kind-${one.name}', isChosen: one == kind, onTap: () => onChosen(one)),
      ],
    ),
  );
}
