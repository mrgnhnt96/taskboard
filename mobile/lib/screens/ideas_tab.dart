import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../models/later.dart';
import '../parts/press.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'thing_page.dart';

({String state, Tone tone}) _lookOf(IdeaRow idea) => switch (idea) {
  IdeaRow(planning: true) => (state: 'Planning', tone: Tone.working),
  IdeaRow(state: IdeaState.reported) => (state: 'Report ready', tone: Tone.needs),
  IdeaRow(state: IdeaState.digging) => (state: 'Researching', tone: Tone.working),
  IdeaRow(state: IdeaState.planned) => (state: 'Planned', tone: Tone.idle),
  _ => (state: 'Not looked into', tone: Tone.idle),
};

class IdeasTab extends StatelessWidget {
  const IdeasTab({super.key});

  @override
  Widget build(BuildContext context) => Following<IdeaRow>(
    make: (mac) => mac.ideas(),
    comesFirst: (one, other) => one.updatedAt.isAfter(other.updatedAt),
    builder: (context, ideas) {
      final frame = Frame.of(context);
      return PageFrame(
        id: 'ideas',
        title: FrameTab.ideas.title,
        isMain: true,
        hasTabs: true,
        trailing: const MacsButton(),
        macs: frame.shown,
        refresh: ideas.refresh,
        more: ideas.hasMore ? ideas.more : null,
        top: frame.topsOf(FrameTab.ideas),
        slivers: [
          ...rowsOf(
            ideas,
            empty: const QuietBlock('No ideas yet'),
            row: (one) {
              final idea = one.item, look = _lookOf(idea);
              return ItemRow(
                id: 'idea-${idea.ref}',
                glyph: Glyph.ideas,
                tone: look.tone,
                title: idea.title,
                about: About(look.state, tone: look.tone),
                where: [idea.project, ?frame.nameOf(one.mac)].join(' · '),
                onTap: () => frame.push(
                  ThingPlace(
                    one.mac,
                    tab: FrameTab.ideas,
                    id: 'idea',
                    title: idea.title,
                    state: look.state,
                    glyph: Glyph.ideas,
                    tone: look.tone,
                    ref: idea.ref,
                    project: idea.project,
                  ),
                ),
              );
            },
          ),
          SliverToBoxAdapter(child: _BacklogLink(() => frame.push(const BacklogPlace()))),
        ],
      );
    },
  );
}

/// The way to the backlog, after the ideas.
class _BacklogLink extends StatelessWidget {
  const _BacklogLink(this.open);

  final VoidCallback open;

  @override
  Widget build(BuildContext context) => Following<IssueRow>(
    make: (mac) => mac.backlog(),
    comesFirst: BacklogPlace.comesFirst,
    builder: (context, issues) {
      final palette = Palette.of(context);
      return Padding(
        padding: const EdgeInsets.only(top: Space.group, bottom: Space.gutter),
        child: Press(
          id: 'backlog',
          onTap: open,
          builder: (context, isPressed) => Container(
            color: isPressed ? palette.sunken : null,
            constraints: const BoxConstraints(minHeight: Measure.button),
            padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
            child: Row(
              spacing: Space.item,
              children: [
                GlyphIcon(Glyph.backlog, color: palette.faint),
                Expanded(child: Words('Backlog', TypeStyle.body, color: palette.text)),
                if (!issues.isUnknown)
                  Words(
                    issues.total == 0 ? 'Empty' : '${issues.total} open',
                    TypeStyle.meta,
                    color: palette.faint,
                  ),
                GlyphIcon(Glyph.go, size: 16, color: palette.faint),
              ],
            ),
          ),
        ),
      );
    },
  );
}

/// What was found and waits to be done. It's in Ideas, so the tabs stay.
class BacklogPlace extends Place {
  const BacklogPlace();

  @override
  FrameTab get tab => FrameTab.ideas;
  @override
  bool get keepsTabs => true;

  static bool comesFirst(IssueRow one, IssueRow other) => one.createdAt.isAfter(other.createdAt);

  static const _looks = {
    IssueKind.bug: ('Bug', Glyph.bug, Tone.failed),
    IssueKind.gap: ('Gap', Glyph.gap, Tone.needs),
    IssueKind.follow: ('Follow-up', Glyph.follow, Tone.working),
    IssueKind.clean: ('Cleanup', Glyph.clean, Tone.idle),
    IssueKind.unknown: ('Backlog item', Glyph.backlog, Tone.idle),
  };

  @override
  Widget page(BuildContext context) => Following<IssueRow>(
    make: (mac) => mac.backlog(),
    comesFirst: comesFirst,
    builder: (context, issues) {
      final frame = Frame.of(context);
      return PageFrame(
        id: 'backlog',
        title: 'Backlog',
        isMain: true,
        hasTabs: true,
        leave: Leave.back,
        leaveLabel: 'Back to Ideas',
        trailing: const MacsButton(),
        macs: frame.shown,
        refresh: issues.refresh,
        more: issues.hasMore ? issues.more : null,
        slivers: rowsOf(
          issues,
          empty: const QuietBlock('Nothing in the backlog'),
          row: (one) {
            final issue = one.item;
            final (state, glyph, tone) = _looks[issue.kind]!;
            return ItemRow(
              id: 'issue-${issue.ref}',
              glyph: glyph,
              tone: tone,
              title: issue.title,
              about: About(state, tone: tone, rest: issue.goal?.name),
              where: [issue.project, ?frame.nameOf(one.mac)].join(' · '),
              onTap: () => frame.push(
                ThingPlace(
                  one.mac,
                  tab: FrameTab.ideas,
                  id: 'issue',
                  title: issue.title,
                  state: state,
                  glyph: glyph,
                  tone: tone,
                  ref: issue.ref,
                  project: issue.project,
                ),
              ),
            );
          },
        ),
      );
    },
  );
}
