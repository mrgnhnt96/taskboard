import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/new_menu.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../ideas/reading.dart';
import '../models/later.dart';
import '../models/work.dart';
import '../parts/buttons.dart';
import '../parts/press.dart';
import '../parts/rising.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'ideas/idea_page.dart';
import 'needs/shelves.dart';
import 'thing_page.dart';

/// Which group each idea is in.
class IdeaGroups {
  /// `readyGoals` are the goals nothing has been run of, by their Mac and ref.
  IdeaGroups({
    required List<Placed<IdeaRow>> reported,
    required List<Placed<IdeaRow>> researching,
    required List<Placed<IdeaRow>> fresh,
    required List<Placed<IdeaRow>> planned,
    required Set<String> readyGoals,
  }) : this._(
         reported: reported,
         researching: researching,
         fresh: fresh,
         planned: planned,
         isReady: (one) => one.item.goal != null && readyGoals.contains('${one.mac.id} ${one.item.goal}'),
       );

  IdeaGroups._({
    required List<Placed<IdeaRow>> reported,
    required List<Placed<IdeaRow>> researching,
    required List<Placed<IdeaRow>> fresh,
    required List<Placed<IdeaRow>> planned,
    required bool Function(Placed<IdeaRow>) isReady,
  }) : toDecide = [...reported.where((one) => !one.item.planning), ...planned.where(isReady)]..sort(_byQuestions),
       withClaude = [...researching, ...reported.followedBy(fresh).where((one) => one.item.planning)]..sort(_byChange),
       fresh = [...fresh.where((one) => !one.item.planning)],
       planned = [...planned.where((one) => !isReady(one))];

  /// Most questions first, then the last changed.
  final List<Placed<IdeaRow>> toDecide;
  final List<Placed<IdeaRow>> withClaude;
  final List<Placed<IdeaRow>> fresh;

  /// The ones whose goal has been run.
  final List<Placed<IdeaRow>> planned;

  static int _byQuestions(Placed<IdeaRow> one, Placed<IdeaRow> other) =>
      switch (other.item.questions.compareTo(one.item.questions)) {
        0 => _byChange(one, other),
        final order => order,
      };

  static int _byChange(Placed<IdeaRow> one, Placed<IdeaRow> other) => other.item.updatedAt.compareTo(one.item.updatedAt);
}

/// Every idea from the shown Macs, by what it waits for.
class IdeasTab extends StatefulWidget {
  const IdeasTab({super.key});

  @override
  State<IdeasTab> createState() => _IdeasTabState();
}

class _IdeasTabState extends State<IdeasTab> {
  final _reported = _ideas(IdeaState.reported);
  final _researching = _ideas(IdeaState.digging);
  final _fresh = _ideas(IdeaState.new_);
  final _planned = _ideas(IdeaState.planned);
  final _shelved = _ideas(IdeaState.shelved);

  /// Goals nothing has been run of. An idea that became one of them has a plan to read.
  final _ready = Together<GoalRow>(
    (mac) => mac.goals(GoalState.ready),
    comesFirst: (one, other) => one.updatedAt.isAfter(other.updatedAt),
  );
  final _open = <IdeaState>{};

  late final _lists = [_reported, _researching, _fresh, _planned, _shelved];
  late final _changes = Listenable.merge([..._lists, _ready]);

  /// As the board lists them: those with a question first, then the last changed.
  static Together<IdeaRow> _ideas(IdeaState state) => Together<IdeaRow>(
    (mac) => mac.ideas(state: state),
    comesFirst: (one, other) => (one.questions > 0) == (other.questions > 0)
        ? one.updatedAt.isAfter(other.updatedAt)
        : one.questions > 0,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final shown = Frame.of(context).shown;
    for (final list in [..._lists, _ready]) {
      list.follow(shown);
    }
  }

  @override
  void dispose() {
    for (final list in [..._lists, _ready]) {
      list.dispose();
    }
    super.dispose();
  }

  Future<void> _refresh() => Future.wait([for (final list in [..._lists, _ready]) list.refresh()]);

  /// The groups are read on in the order they're in, and what's put by once it's opened.
  Together<IdeaRow>? get _unfinished => [
    _reported,
    _researching,
    _fresh,
    if (_open.contains(IdeaState.planned)) _planned,
    if (_open.contains(IdeaState.shelved)) _shelved,
  ].where((list) => list.hasMore).firstOrNull;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _changes,
    builder: (context, _) {
      final frame = Frame.of(context);
      final groups = IdeaGroups(
        reported: _reported.rows,
        researching: _researching.rows,
        fresh: _fresh.rows,
        planned: _planned.rows,
        readyGoals: {for (final one in _ready.rows) one.id},
      );
      final unread = _lists.where((list) => list.unreadable.isNotEmpty).firstOrNull;
      final backlog = SliverToBoxAdapter(child: _BacklogLink(() => frame.push(const BacklogPlace())));
      return PageFrame(
        id: 'ideas',
        title: FrameTab.ideas.title,
        isMain: true,
        hasTabs: true,
        trailing: const MacsButton(),
        macs: frame.shown,
        refresh: _refresh,
        more: _unfinished?.more,
        top: frame.topsOf(FrameTab.ideas),
        slivers: [
          if (unread != null) ...unreadableIn(unread),
          if (_lists.every((list) => list.rows.isEmpty)) ...[
            SliverToBoxAdapter(child: _empty(frame, isUnread: unread != null)),
            backlog,
          ] else ...[
            ..._group('Ready to decide', groups.toDecide),
            ..._group('With Claude', groups.withClaude),
            ..._group('Not looked into', groups.fresh),
            if (_reported.hasMore || _researching.hasMore || _fresh.hasMore)
              const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
            backlog,
            ..._putBy('Planned', Glyph.goals, IdeaState.planned, _planned, groups.planned),
            ..._putBy('Shelved', Glyph.clock, IdeaState.shelved, _shelved, _shelved.rows),
          ],
        ],
      );
    },
  );

  Widget _empty(Frame frame, {required bool isUnread}) {
    if (_lists.any((list) => list.isLoading)) return const SkeletonRows();
    if (isUnread) return const SizedBox.shrink();
    if (_lists.any((list) => list.isUnknown)) return const QuietBlock('Nothing read yet');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        const QuietBlock('No ideas yet'),
        Builder(
          builder: (context) => Padding(
            padding: Sides.of(context),
            child: Pill(
              'Write one down',
              id: 'write-idea',
              look: PillLook.raised,
              onTap: () => frame.make(NewThing.idea),
            ),
          ),
        ),
      ],
    );
  }

  List<Widget> _group(String title, List<Placed<IdeaRow>> rows) => [
    if (rows.isNotEmpty) ...[
      SliverToBoxAdapter(child: GroupHeading(title)),
      SliverList.builder(itemCount: rows.length, itemBuilder: (context, place) => _row(context, rows[place])),
    ],
  ];

  Widget _row(BuildContext context, Placed<IdeaRow> one) {
    final frame = Frame.of(context);
    final Placed(:mac, item: idea) = one;
    final (state, tone) = idea.look(
      isPlanReady: idea.state == IdeaState.planned,
      hasDraft: frame.drafts.hasAnswer(mac.id, idea.ref),
    );
    return Semantics(
      key: ValueKey(one.id),
      identifier: 'mac-${mac.id}',
      container: true,
      explicitChildNodes: true,
      child: ItemRow(
        id: 'idea-${idea.ref}',
        glyph: Glyph.ideas,
        tone: tone,
        title: idea.title,
        about: state == null ? null : About(state, tone: tone),
        where: [idea.project, ?frame.nameOf(mac)].join(' · '),
        onTap: () => frame.push(IdeaPlace(mac.id, idea.ref)),
      ),
    );
  }

  /// Ideas that wait for nothing, behind a row that opens.
  List<Widget> _putBy(
    String title,
    Glyph glyph,
    IdeaState state,
    Together<IdeaRow> list,
    List<Placed<IdeaRow>> rows,
  ) {
    if (rows.isEmpty) return const [];
    final isOpen = _open.contains(state), frame = Frame.of(context);
    return [
      SliverToBoxAdapter(
        child: ShelfRow(
          title,
          id: state.name,
          glyph: glyph,
          // Those with a plan to read are in a group above.
          count: list.total - (list.rows.length - rows.length),
          isOpen: isOpen,
          onTap: () => setState(() => isOpen ? _open.remove(state) : _open.add(state)),
        ),
      ),
      if (isOpen)
        SliverList.builder(
          itemCount: rows.length,
          itemBuilder: (_, place) {
            final Placed(:mac, item: idea) = rows[place];
            return Rising(
              key: ValueKey(rows[place].id),
              child: KeptRow(
                id: 'idea-${idea.ref}',
                mac: mac.id,
                title: idea.title,
                about: [idea.project, ?frame.nameOf(mac)].join(' · '),
                onTap: () => frame.push(IdeaPlace(mac.id, idea.ref)),
              ),
            );
          },
        ),
      if (isOpen && list.hasMore) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
    ];
  }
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
