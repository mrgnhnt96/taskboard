import 'package:flutter/widgets.dart';

import '../../compose/attached.dart';
import '../../compose/composer.dart';
import '../../compose/drafts.dart';
import '../../frame/new_menu.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Closes the sheet and does what was chosen in it.
VoidCallback _then(BuildContext context, VoidCallback act, {bool isChoice = false}) => () {
  if (isChoice) Haptic.choose.play();
  Navigator.of(context).pop();
  act();
};

class KindsSheet extends StatelessWidget {
  const KindsSheet(this.composer, {super.key});

  final Composer composer;

  @override
  Widget build(BuildContext context) => SheetFrame(
    'Make it a',
    id: 'kinds',
    children: [
      for (final thing in NewThing.values)
        Choice(
          thing.title,
          id: 'make-${thing.name}',
          glyph: thing.glyph,
          isChosen: thing == composer.thing,
          onTap: _then(context, () => composer.change(thing), isChoice: true),
        ),
    ],
  );
}

class KeepSheet extends StatelessWidget {
  const KeepSheet(this.composer, {super.key});

  final Composer composer;

  @override
  Widget build(BuildContext context) => SheetFrame(
    'Keep this draft?',
    id: 'keep',
    children: [
      Choice('Keep it', id: 'keep-draft', glyph: Glyph.tick, onTap: _then(context, composer.keepDraft)),
      Choice(
        'Delete it',
        id: 'delete-draft',
        glyph: Glyph.bin,
        isGrave: true,
        onTap: _then(context, composer.deleteDraft),
      ),
    ],
  );
}

/// A planned task was changed.
class KeepChangesSheet extends StatelessWidget {
  const KeepChangesSheet(this.composer, {super.key});

  final Composer composer;

  @override
  Widget build(BuildContext context) => SheetFrame(
    'Keep your changes?',
    id: 'keep-changes',
    children: [
      Choice('Keep them', id: 'keep-edits', glyph: Glyph.tick, onTap: _then(context, composer.keepChanges)),
      Choice(
        'Undo them',
        id: 'undo-edits',
        glyph: Glyph.bin,
        isGrave: true,
        onTap: _then(context, composer.undoChanges),
      ),
    ],
  );
}

/// There's a draft of that kind already.
class ClashSheet extends StatelessWidget {
  const ClashSheet(this.composer, this.words, this.draft, {super.key});

  final Composer composer;
  final Bringing words;
  final Writing draft;

  @override
  Widget build(BuildContext context) {
    final thing = words.thing;
    return SheetFrame(
      'You have ${thing == NewThing.idea ? 'an' : 'a'} ${thing.title.toLowerCase()} draft',
      id: 'clash',
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.gutter, 0, Space.gutter, Space.item),
          child: Words(
            draft.hasWords ? Writing.mix([draft.words, draft.detail]) : Attached.count(draft.attached),
            TypeStyle.body,
            color: Palette.of(context).prose,
            maxLines: 4,
          ),
        ),
        Choice(
          words.writing.attached.isEmpty ? 'Add these words to it' : 'Add this to it',
          id: 'add-words',
          glyph: Glyph.plus,
          onTap: _then(context, () => composer.settle(words, adding: true)),
        ),
        Choice(
          'Replace it',
          id: 'replace-draft',
          glyph: Glyph.again,
          onTap: _then(context, () => composer.settle(words, adding: false)),
        ),
      ],
    );
  }
}

/// The backlog has it already.
class MatchSheet extends StatefulWidget {
  const MatchSheet(this.composer, this.matches, {super.key});

  final Composer composer;
  final List<({String ref, String title})> matches;

  @override
  State<MatchSheet> createState() => _MatchSheetState();
}

class _MatchSheetState extends State<MatchSheet> {
  late var _chosen = widget.matches.first;

  @override
  Widget build(BuildContext context) => SheetFrame(
    'Already in the backlog',
    id: 'match',
    children: [
      for (final one in widget.matches)
        if (widget.matches.length == 1)
          ItemRow(
            id: 'match-${one.ref}',
            glyph: Glyph.backlog,
            tone: Tone.idle,
            title: one.title,
            about: About(null, rest: one.ref),
          )
        else
          Choice(
            one.title,
            id: 'match-${one.ref}',
            glyph: Glyph.backlog,
            about: one.ref,
            isChosen: one.ref == _chosen.ref,
            onTap: () {
              Haptic.choose.play();
              setState(() => _chosen = one);
            },
          ),
      Padding(
        padding: const EdgeInsets.fromLTRB(Space.gutter, Space.item, Space.gutter, 0),
        child: ButtonRow([
          Pill('Start a new task', id: 'start-new', onTap: _then(context, () => widget.composer.send(How.anew))),
          Pill(
            'Start this one',
            id: 'start-this',
            look: PillLook.main,
            glyph: Glyph.face,
            onTap: _then(context, () => widget.composer.start(_chosen)),
          ),
        ]),
      ),
    ],
  );
}
