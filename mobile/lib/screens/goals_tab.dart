import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../compose/drafts.dart';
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
import '../plan/reading.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../work/goal_standing.dart';
import '../work/start_time.dart';
import 'plan/plan_page.dart';
import 'releases/releases_link.dart';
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
  final _plans = Together<GoalPlan>(
    (mac) => mac.goalPlans(),
    comesFirst: (one, other) => one.createdAt.isAfter(other.createdAt),
  );
  late final _lists = [_running, _ready, _finished];

  Listenable? _changes;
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
    _plans.follow(frame.shown);
    _changes ??= Listenable.merge([..._lists, _plans, frame.needsDesk.items]);
  }

  @override
  void dispose() {
    for (final list in _lists) {
      list.dispose();
    }
    _plans.dispose();
    super.dispose();
  }

  Future<void> _refresh(Frame frame) =>
      Future.wait([for (final list in _lists) list.refresh(), _plans.refresh(), frame.needsDesk.items.refresh()]);

  static bool _isIn(Spot? kept, Placed one, String project) =>
      kept == null || kept == (mac: one.mac.id, project: project);

  Map<GoalGroup, List<_Standing>> _grouped(Frame frame) {
    final kept = frame.filterOf(FrameTab.goals);
    final needs = {for (final mac in frame.shown) mac: frame.needsDesk.items.wholeOf(mac)};
    final groups = {for (final group in GoalGroup.values) group: <_Standing>[]};
    for (final list in _lists) {
      for (final one in list.rows) {
        if (!_isIn(kept, one, one.item.project)) continue;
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
    final frame = Frame.of(context), groups = _grouped(frame), kept = frame.filterOf(FrameTab.goals);
    final plans = [
      for (final one in _plans.rows)
        if (_isIn(kept, one, one.item.project)) one,
    ];
    final finished = groups[GoalGroup.finished]!;
    final shown = _showsOlder ? finished : finished.take(_few).toList();
    final isEmpty = plans.isEmpty && groups.values.every((group) => group.isEmpty);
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
      head: ProjectFilter(
        FrameTab.goals,
        onPicked: () => setState(() => _showsOlder = false),
        beside: const ReleasesLink(),
      ),
      refresh: () => _refresh(frame),
      more: next?.more,
      top: frame.topsOf(FrameTab.goals),
      slivers: [
        for (final mac in frame.shown)
          if (mac.limitEnds case final at?)
            SliverToBoxAdapter(
              child: Builder(
                builder: (context) => InSides(
                  more: const EdgeInsets.only(top: Space.related),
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
                project: kept,
                none: 'No goals',
                onShowAll: () {
                  setState(() => _showsOlder = false);
                  frame.keepTo(FrameTab.goals, null);
                  frame.showOnly(null);
                },
                empty: _none(context),
              ),
            ),
          ),
        if (plans.isNotEmpty) ...[
          const SliverToBoxAdapter(child: GroupHeading('New')),
          SliverList.builder(itemCount: plans.length, itemBuilder: (_, place) => _planRow(frame, plans[place])),
        ],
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
              kept != null && _finished.hasMore
                  ? 'Show older'
                  : 'Show ${kept == null ? _finished.total - shown.length : older} older',
              id: 'show-older',
              onTap: () => setState(() => _showsOlder = true),
            ),
          ),
        if (!isEmpty && next != null) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
      ],
    );
  }

  /// One that Claude is planning, or the task it became. It moves to the goals once it's one of them.
  Widget _planRow(Frame frame, Placed<GoalPlan> one) {
    final Placed(:mac, item: plan) = one;
    final reading = PlanReading(plan, null, mac);
    return rowOn(
      one,
      ItemRow(
        id: 'plan-${plan.id}',
        glyph: reading.glyph,
        tone: reading.tone,
        title: plan.row?.title ?? plan.words,
        about: About(reading.stage == PlanStage.ready ? 'Plan ready' : reading.state, tone: reading.tone),
        where: [if (frame.filterOf(FrameTab.goals) == null) plan.project, ?frame.nameOf(mac)].join(' · '),
        onTap: () => frame.push(PlanPlace(mac.id, plan.id)),
      ),
    );
  }

  Widget _row(Frame frame, _Standing standing) {
    final (:one, standing: stands) = standing;
    return rowOn(
      one,
      GoalLine(
        stands,
        one.mac,
        where: [if (frame.filterOf(FrameTab.goals) == null) one.item.project, ?frame.nameOf(one.mac)],
        onTap: () => frame.push(GoalPlace(one.mac.id, one.item.ref)),
      ),
    );
  }

  Widget _none(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const QuietBlock('No goals yet', text: 'Goals group tasks that run in order.'),
      InSides(
        child: LinkWords('New prompt', id: 'new-goal', isFlush: true, onTap: () => Frame.read(context).make(NewThing.prompt)),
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
