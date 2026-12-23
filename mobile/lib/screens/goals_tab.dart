import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/new_menu.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../models/work.dart';
import '../needs/back.dart';
import '../parts/buttons.dart';
import '../parts/notice.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../work/goal_standing.dart';
import '../work/start_time.dart';
import 'releases_page.dart';
import 'work/goal_page.dart';
import 'work/project_filter.dart';
import 'work/work_rows.dart';

typedef _Standing = ({Placed<GoalRow> one, GoalStanding standing});

/// Every goal from the shown Macs, by what holds it up.
class GoalsTab extends StatefulWidget {
  const GoalsTab({super.key});

  static bool comesFirst(GoalRow one, GoalRow other) => one.updatedAt.isAfter(other.updatedAt);

  @override
  State<GoalsTab> createState() => _GoalsTabState();
}

class _GoalsTabState extends State<GoalsTab> {
  /// How many finished goals show before more are asked for.
  static const _few = 3;

  static const _order = [
    GoalStage.needs,
    GoalStage.design,
    GoalStage.failed,
    GoalStage.closed,
    GoalStage.review,
    GoalStage.working,
  ];

  final _running = _goals(GoalState.running);
  final _ready = _goals(GoalState.ready);
  final _finished = _goals(GoalState.finished);
  late final _lists = [_running, _ready, _finished];

  Listenable? _changes;
  String? _project;
  var _showsOlder = false;

  static Together<GoalRow> _goals(GoalState state) => Together<GoalRow>(
    (mac) => mac.goals(state),
    comesFirst: GoalsTab.comesFirst,
  );

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final frame = Frame.of(context);
    for (final list in _lists) {
      list.follow(frame.shown);
    }
    _changes ??= Listenable.merge([..._lists, frame.needsDesk.items]);
  }

  @override
  void dispose() {
    for (final list in _lists) {
      list.dispose();
    }
    super.dispose();
  }

  Future<void> _refresh(Frame frame) =>
      Future.wait([for (final list in _lists) list.refresh(), frame.needsDesk.items.refresh()]);

  void _pick(String? project) => setState(() {
    _project = project;
    _showsOlder = false;
  });

  Map<GoalGroup, List<_Standing>> _grouped(Frame frame) {
    final needs = {for (final mac in frame.shown) mac: frame.needsDesk.items.wholeOf(mac)};
    final groups = {for (final group in GoalGroup.values) group: <_Standing>[]};
    for (final list in _lists) {
      for (final one in list.rows) {
        if (_project != null && one.item.project != _project) continue;
        final standing = GoalStanding(one.item, needs: needs[one.mac]);
        groups[standing.stage.group]!.add((one: one, standing: standing));
      }
    }
    int place(_Standing one) => switch (_order.indexOf(one.standing.stage)) {
      -1 => _order.length,
      final place => place,
    };
    for (final group in [GoalGroup.stuck, GoalGroup.running]) {
      groups[group]!.sort(
        (one, other) => switch (place(one) - place(other)) {
          0 => other.one.item.updatedAt.compareTo(one.one.item.updatedAt),
          final order => order,
        },
      );
    }
    return groups;
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: _changes!, builder: (context, _) => _page(context));

  Widget _page(BuildContext context) {
    final frame = Frame.of(context), groups = _grouped(frame);
    final finished = groups[GoalGroup.finished]!;
    final shown = _showsOlder ? finished : finished.take(_few).toList();
    final isEmpty = groups.values.every((group) => group.isEmpty);
    // Finished goals are read on once they're asked for, or when the project has too few of them yet.
    final next = [
      _running,
      _ready,
      if (_showsOlder || finished.length < _few) _finished,
    ].where((list) => list.hasMore).firstOrNull;
    final older = finished.length - shown.length;
    return PageFrame(
      id: 'goals',
      title: FrameTab.goals.title,
      isMain: true,
      hasTabs: true,
      trailing: const MacsButton(),
      macs: frame.shown,
      head: ProjectFilter(_project, onPick: _pick, beside: const ReleasesLink()),
      refresh: () => _refresh(frame),
      more: next?.more,
      top: frame.topsOf(FrameTab.goals),
      slivers: [
        for (final mac in frame.shown)
          if (mac.limitEnds case final at?)
            SliverToBoxAdapter(
              child: Builder(
                builder: (context) => Padding(
                  padding: Sides.of(context) + const EdgeInsets.only(top: Space.related),
                  child: Notice(
                    'Usage limit reached${switch (frame.nameOf(mac)) {
                      null => '',
                      final name => ' on $name',
                    }}. Work starts again at ${mac.startWordsAt(mac.onItsClock(at))}.',
                    id: 'usage-limit',
                    tone: Tone.idle,
                    glyph: Glyph.clock,
                  ),
                ),
              ),
            ),
        for (final list in _lists) ...unreadableIn(list),
        if (isEmpty)
          SliverToBoxAdapter(
            child: Builder(
              builder: (context) => nothingIn(
                context,
                _lists,
                project: _project,
                none: 'No goals',
                onShowAll: () {
                  _pick(null);
                  frame.showOnly(null);
                },
                empty: _none(context),
              ),
            ),
          ),
        for (final group in GoalGroup.values)
          if (group == GoalGroup.finished ? shown : groups[group]! case final rows when rows.isNotEmpty) ...[
            SliverToBoxAdapter(child: GroupHeading(group.title)),
            SliverList.builder(
              itemCount: rows.length,
              itemBuilder: (_, place) => _row(frame, rows[place]),
            ),
          ],
        if (!_showsOlder && shown.isNotEmpty && (older > 0 || _finished.hasMore))
          SliverToBoxAdapter(
            child: RowsLink(
              // With a project, how many are left is only known once all were read.
              _project != null && _finished.hasMore
                  ? 'Show older'
                  : 'Show ${_project == null ? _finished.total - shown.length : older} older',
              id: 'show-older',
              onTap: () => setState(() => _showsOlder = true),
            ),
          ),
        if (!isEmpty && next != null) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
      ],
    );
  }

  Widget _row(Frame frame, _Standing standing) {
    final (:one, standing: stands) = standing;
    return rowOn(
      one,
      GoalLine(
        stands,
        one.mac,
        where: [if (_project == null) one.item.project, ?frame.nameOf(one.mac)],
        onTap: () => frame.push(GoalPlace(one.mac.id, one.item.ref)),
      ),
    );
  }

  Widget _none(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const QuietBlock('No goals yet', text: 'Goals group tasks that run in order.'),
      Padding(
        padding: Sides.of(context),
        child: LinkWords('New goal', id: 'new-goal', isFlush: true, onTap: () => Frame.read(context).make(NewThing.goal)),
      ),
    ],
  );
}

extension on MacStore {
  /// When the last of the usage limits that are used up starts anew.
  DateTime? get limitEnds {
    final ends = [
      for (final one in mac?.usage ?? const [])
        if (one.pct >= 100)
          if (one.resetsAt case final DateTime at? when at.isAfter(clock.now())) at,
    ]..sort();
    return ends.lastOrNull;
  }
}
