import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/macs_sheet.dart';
import '../../frame/page_frame.dart';
import '../../frame/rows.dart';
import '../../frame/together.dart';
import '../../models/later.dart';
import '../../needs/deed.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/rising.dart';
import '../../parts/rows.dart';
import '../../store/contents.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/dropped.dart';
import '../../work/issue_desk.dart';
import '../../work/issue_look.dart';
import 'issue_page.dart';
import 'project_filter.dart';
import 'swiped.dart';
import 'work_rows.dart';

/// What was found and waits to be done. It's in Ideas, so the tabs stay.
class BacklogPlace extends Place {
  const BacklogPlace();

  @override
  FrameTab get tab => FrameTab.ideas;
  @override
  bool get keepsTabs => true;

  static bool comesFirst(IssueRow one, IssueRow other) => one.createdAt.isAfter(other.createdAt);

  @override
  Widget page(BuildContext context) => const _BacklogPage();
}

class _BacklogPage extends StatefulWidget {
  const _BacklogPage();

  @override
  State<_BacklogPage> createState() => _BacklogPageState();
}

class _BacklogPageState extends State<_BacklogPage> {
  final _items = Together<IssueRow>((mac) => mac.backlog(), comesFirst: BacklogPlace.comesFirst);

  /// What's being done with a row, by its Mac and ref.
  final _deeds = <String, Deed>{};
  final _swiped = ValueNotifier<String?>(null);
  Listenable? _changes;
  late Frame _frame;
  var _showsDropped = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final frame = _frame = Frame.of(context);
    _items.follow(frame.shown);
    _changes ??= Listenable.merge([_items, frame.droppedIssues]);
  }

  @override
  void dispose() {
    _frame.forgetFilter(FrameTab.ideas);
    _items.dispose();
    _swiped.dispose();
    for (final deed in _deeds.values) {
      deed.dispose();
    }
    super.dispose();
  }

  Deed _deedOf(Placed<IssueRow> one) => _deeds[one.id] ??= Deed();

  void _drop(Frame frame, Placed<IssueRow> one) {
    final deed = _deedOf(one);
    if (deed.doing == null) dropIssue(frame, one.mac, one.item, deed).ignore();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: _changes!, builder: (context, _) => _page(context));

  Widget _page(BuildContext context) {
    final frame = Frame.of(context), kept = frame.filterOf(FrameTab.ideas);
    final rows = [
      for (final one in _items.rows)
        if (kept == null || kept == (mac: one.mac.id, project: one.item.project)) one,
    ];
    final dropped = [
      for (final one in frame.droppedIssues.today)
        if (kept == null || kept == (mac: one.mac, project: one.issue.project))
          if (frame.shown.where((mac) => mac.id == one.mac).firstOrNull case final mac?)
            if (mac.canReopenIssues) (one, mac),
    ];
    // A row, or the project the next ones are about.
    final lines = <Object>[];
    if (kept == null) {
      final projects = <String, List<Placed<IssueRow>>>{};
      for (final one in rows) {
        (projects[one.item.project] ??= []).add(one);
      }
      for (final project in projects.keys.toList()..sort()) {
        lines
          ..add(project)
          ..addAll(projects[project]!);
      }
    } else {
      lines.addAll(rows);
    }
    return PageFrame(
      id: 'backlog',
      title: 'Backlog',
      isMain: true,
      hasTabs: true,
      leave: Leave.back,
      leaveLabel: 'Back to Ideas',
      trailing: const MacsButton(),
      macs: frame.shown,
      head: const ProjectFilter(FrameTab.ideas),
      refresh: _items.refresh,
      more: _items.hasMore ? _items.more : null,
      slivers: [
        ...unreadableIn(_items),
        if (lines.isEmpty)
          SliverToBoxAdapter(
            child: Builder(
              builder: (context) => nothingIn(
                context,
                [_items],
                project: kept,
                none: 'No open items',
                onShowAll: () {
                  frame.keepTo(FrameTab.ideas, null);
                  frame.showOnly(null);
                },
                empty: const QuietBlock(
                  'Nothing in the backlog',
                  text: 'Follow-ups and bugs that agents find land here.',
                ),
              ),
            ),
          )
        else
          SliverList.builder(
            itemCount: lines.length,
            itemBuilder: (_, place) => switch (lines[place]) {
              final Placed<IssueRow> one => _row(frame, one),
              final project => GroupHeading('$project', key: ValueKey(project)),
            },
          ),
        if (lines.isNotEmpty && _items.hasMore) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
        if (dropped.isNotEmpty) ..._droppedToday(frame, dropped),
      ],
    );
  }

  Widget _row(Frame frame, Placed<IssueRow> one) {
    final Placed(:mac, item: issue) = one;
    final deed = _deedOf(one);
    return rowOn(
      one,
      ListenableBuilder(
        listenable: Listenable.merge([deed, mac]),
        builder: (context, _) {
          final canDrop = Reading.of(mac).whyNothingCanBeSent == null && deed.doing == null;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Swiped(
                id: 'issue-${issue.ref}',
                words: 'Drop',
                glyph: Glyph.no,
                open: _swiped,
                onTap: canDrop ? () => _drop(frame, one) : null,
                child: IssueLine(
                  issue,
                  where: [?frame.nameOf(mac)],
                  actions: canDrop ? {'Drop': () => _drop(frame, one)} : null,
                  onTap: () => frame.push(IssuePlace(mac.id, issue.ref)),
                ),
              ),
              if (deed.failure case final failure?)
                InSides(
                  more: const EdgeInsets.only(bottom: Space.item),
                  child: Notice(
                    failure.words,
                    id: 'failure',
                    tone: Tone.failed,
                    glyph: Glyph.stop,
                    actions: [
                      if (failure.canTryAgain)
                        LinkWords(
                          failure.act.again,
                          id: 'again',
                          onTap: deed.doing == null ? () => deed.again().ignore() : null,
                        ),
                    ],
                  ),
                ),
            ],
          );
        },
      ),
    );
  }

  List<Widget> _droppedToday(Frame frame, List<(DroppedIssue, MacStore)> dropped) => [
    SliverToBoxAdapter(
      child: Padding(
        padding: const EdgeInsets.only(top: Space.group),
        child: FoldHeading(
          'Dropped today',
          id: 'dropped-today',
          count: '${dropped.length}',
          isOpen: _showsDropped,
          hint: _showsDropped ? 'Hides them' : 'Shows them',
          onTap: () => setState(() => _showsDropped = !_showsDropped),
        ),
      ),
    ),
    if (_showsDropped)
      SliverList.builder(
        itemCount: dropped.length,
        itemBuilder: (_, place) {
          final (one, mac) = dropped[place];
          return Rising(
            key: ValueKey('dropped ${one.id}'),
            child: Semantics(
              identifier: 'mac-${mac.id}',
              container: true,
              explicitChildNodes: true,
              child: _DroppedRow(one, mac),
            ),
          );
        },
      ),
  ];
}

/// Something that was dropped, and the way back.
class _DroppedRow extends StatelessWidget {
  const _DroppedRow(this.one, this.mac);

  final DroppedIssue one;
  final MacStore mac;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), frame = Frame.of(context), issue = one.issue;
    return ListenableBuilder(
      listenable: Listenable.merge([one.deed, mac]),
      builder: (context, _) {
        final canReopen = Reading.of(mac).whyNothingCanBeSent == null && one.deed.doing == null;
        final about = [issue.kind.title, issue.project, ?frame.nameOf(mac)].join(' · ');
        return InSides(
          more: const EdgeInsets.symmetric(vertical: Space.related),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                spacing: Space.item,
                children: [
                  Expanded(
                    child: MergeSemantics(
                      child: Semantics(
                        identifier: 'dropped-${issue.ref}',
                        container: true,
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            Words(issue.title, TypeStyle.body, color: palette.text),
                            Words(about, TypeStyle.meta, color: palette.faint),
                          ],
                        ),
                      ),
                    ),
                  ),
                  Pill(
                    'Reopen',
                    id: 'reopen-${issue.ref}',
                    label: 'Reopen ${issue.title}',
                    look: PillLook.raised,
                    isSmall: true,
                    onTap: canReopen ? () => frame.droppedIssues.reopen(one, mac).ignore() : null,
                  ),
                ],
              ),
              if (one.deed.failure case final failure?)
                Padding(
                  padding: const EdgeInsets.only(top: Space.related),
                  child: Notice(failure.words, id: 'failure', tone: Tone.failed, glyph: Glyph.stop),
                ),
            ],
          ),
        );
      },
    );
  }
}
