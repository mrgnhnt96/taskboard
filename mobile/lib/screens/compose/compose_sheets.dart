import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../compose/drafts.dart';
import '../../frame/frame.dart';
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

class ProjectsSheet extends StatelessWidget {
  const ProjectsSheet(this.composer, {super.key});

  final Composer composer;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context);
    return ListenableBuilder(
      listenable: composer.projects,
      builder: (context, _) {
        final homes = composer.homes, chosen = composer.home?.id, projects = composer.projects;
        // The rest is read while the first of them are on the screen.
        if (projects.hasMore) WidgetsBinding.instance.addPostFrameCallback((_) => projects.more().ignore());
        return SheetFrame(
          'Project',
          id: 'projects',
          children: [
            for (final home in homes)
              Choice(
                home.project,
                id: 'project-${home.project}',
                glyph: Glyph.folder,
                about: frame.nameOf(home.mac),
                isChosen: home.id == chosen,
                onTap: _then(context, () => composer.choose(home), isChoice: true),
              ),
            if (projects.hasMore)
              const SkeletonRows(count: 1)
            else if (homes.isEmpty)
              projects.isLoading
                  ? const SkeletonRows(count: 3)
                  : const QuietBlock('No projects yet', id: 'no-projects'),
          ],
        );
      },
    );
  }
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

/// There's a draft of that kind already.
class ClashSheet extends StatelessWidget {
  const ClashSheet(this.composer, this.words, {super.key});

  final Composer composer;
  final Bringing words;

  @override
  Widget build(BuildContext context) {
    final thing = words.thing, draft = Frame.of(context).drafts[thing];
    return SheetFrame(
      'You have ${thing == NewThing.idea ? 'an' : 'a'} ${thing.title.toLowerCase()} draft',
      id: 'clash',
      children: [
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.gutter, 0, Space.gutter, Space.item),
          child: Words(
            Writing.mix([draft.words, draft.detail]),
            TypeStyle.body,
            color: Palette.of(context).prose,
            maxLines: 4,
          ),
        ),
        Choice(
          'Add these words to it',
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
