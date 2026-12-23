import 'package:flutter/widgets.dart' hide Row;

import '../alerts/alert.dart';
import '../frame/frame.dart';
import '../frame/page_frame.dart';
import '../frame/rows.dart';
import '../frame/together.dart';
import '../models/work.dart';
import '../store/contents.dart';
import 'goals_tab.dart';
import 'needs/matter_page.dart';
import 'plan/plan_page.dart';
import 'releases_page.dart';

/// What a tapped notification opens, and the pages Back goes to.
({Place place, List<Place> over}) placeOf(Alert alert) => switch (alert) {
  Alert(what: 'idle') => (place: NoticePlace(alert, id: 'ready-goals'), over: const []),
  Alert(what: 'plan', :final plan?) => (place: PlanPlace(alert.mac, plan), over: const []),
  Alert(what: 'plan', :final ref?) => (place: PlanPlace.ofGoal(alert.mac, ref), over: const []),
  Alert(what: 'goal', ref: _?) => (place: NoticePlace(alert, id: 'goal'), over: const []),
  Alert(what: 'release', ref: _?) => (place: NoticePlace(alert, id: 'release'), over: const [ReleasesPlace()]),
  _ => (place: MatterPlace(alert.mac, alert.key), over: const []),
};

/// A notification's own words, which are there even when its Mac can't be reached. When agents are idle, the goals that
/// are ready to run come with it.
class NoticePlace extends Place {
  NoticePlace(this.alert, {required this.id});

  final Alert alert;

  /// What it opens, as in `goal`.
  final String id;

  @override
  FrameTab get tab => FrameTab.goals;
  @override
  String get mac => alert.mac;

  @override
  Widget page(BuildContext context) {
    if (id != 'ready-goals') return _page(context, const []);
    return Following<GoalRow>(
      key: ValueKey(mac),
      on: mac,
      make: (mac) => mac.goals(GoalState.ready),
      comesFirst: GoalsTab.comesFirst,
      builder: (context, ready) => _page(
        context,
        rowsOf(ready, row: GoalLine.new, empty: const SizedBox.shrink()),
        more: ready.hasMore ? ready.more : null,
      ),
    );
  }

  Widget _page(BuildContext context, List<Widget> slivers, {Future<bool> Function()? more}) {
    final frame = Frame.of(context), on = frame.macs[mac];
    final name = frame.macs.all.length > 1 && !alert.text.contains(on?.name ?? '') ? on?.name : null;
    return PageFrame(
      id: id,
      title: alert.title,
      leave: Leave.back,
      macs: [?on],
      head: PageHead(
        title: alert.title,
        about: [
          if (alert.about.isNotEmpty) alert.about,
          ?name,
        ].join(' · '),
        prose: alert.text,
      ),
      more: more,
      slivers: slivers,
    );
  }
}
