import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../frame/new_menu.dart';
import '../../models/later.dart';
import '../../models/work.dart';
import '../../parts/buttons.dart';
import '../../parts/option_row.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';

/// What happens to it once it's sent.
class ComposeOptions extends StatelessWidget {
  const ComposeOptions(this.composer, {super.key});

  final Composer composer;

  static const _plans = {PlanKind.auto: 'Claude picks', PlanKind.task: 'One task', PlanKind.goal: 'A goal'};
  static const _kinds = {
    IssueKind.bug: 'Bug',
    IssueKind.gap: 'Gap',
    IssueKind.follow: 'Follow-up',
    IssueKind.clean: 'Clean-up',
  };

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), thing = composer.thing;
    final rows = [
      if (thing == NewThing.backlog) _Choices(_kinds, of: 'kind', chosen: composer.writing.kind, onChosen: composer.setKind),
      if (thing == NewThing.prompt && composer.canPick)
        _Choices(
          _plans,
          of: 'as',
          label: 'Plan it as',
          chosen: composer.writing.plan,
          onChosen: composer.setPlan,
        ),
      if (thing == NewThing.prompt)
        OptionRow(
          glyph: Glyph.face,
          label: 'Run it as soon as it’s planned',
          id: 'runs',
          isOn: composer.writing.runs,
          onTap: () => composer.setRuns(!composer.writing.runs),
        ),
      if (composer.canPlanFirst)
        OptionRow(
          glyph: Glyph.prompt,
          label: 'Let Claude plan it first',
          id: 'plans-first',
          isOn: composer.writing.plansFirst,
          onTap: () => composer.setPlansFirst(!composer.writing.plansFirst),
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
    if (rows.isEmpty) return const SizedBox.shrink();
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

/// One of a few.
class _Choices<T extends Enum> extends StatelessWidget {
  const _Choices(this.names, {required this.of, this.label, required this.chosen, required this.onChosen});

  final Map<T, String> names;

  /// What their ids start with.
  final String of;

  /// Said by VoiceOver. The words of each say it to everyone else.
  final String? label;
  final T chosen;
  final ValueChanged<T> onChosen;

  @override
  Widget build(BuildContext context) => Padding(
    padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
    child: Semantics(
      label: label,
      container: label != null,
      explicitChildNodes: true,
      child: Wrap(
        spacing: Space.related,
        runSpacing: Space.related,
        children: [
          for (final MapEntry(key: one, value: name) in names.entries)
            ChoiceChip(name, id: '$of-${one.name}', isChosen: one == chosen, onTap: () => onChosen(one)),
        ],
      ),
    ),
  );
}
