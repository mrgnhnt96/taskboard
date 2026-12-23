import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../frame/new_menu.dart';
import '../../models/later.dart';
import '../../parts/option_row.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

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
      children: [for (final MapEntry(key: one, value: name) in _names.entries) _pill(context, one, name)],
    ),
  );

  Widget _pill(BuildContext context, IssueKind one, String name) {
    final palette = Palette.of(context), isChosen = one == kind;
    return Press(
      id: 'kind-${one.name}',
      isChosen: isChosen,
      scale: .97,
      corner: Measure.hit / 2,
      onTap: () {
        Haptic.choose.play();
        onChosen(one);
      },
      builder: (_, _) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.inside),
        decoration: BoxDecoration(
          color: palette.raised,
          borderRadius: BorderRadius.circular(Measure.hit / 2),
          border: Border.all(color: isChosen ? palette.primary : palette.outline, width: isChosen ? 2 : 1),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: Space.inside,
          children: [
            if (isChosen) GlyphIcon(Glyph.tick, size: 16, color: palette.primary),
            Flexible(child: Words(name, TypeStyle.metaStrong, color: palette.text)),
          ],
        ),
      ),
    );
  }
}
