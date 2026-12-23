import 'package:flutter/widgets.dart';

import '../../parts/buttons.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/goal_standing.dart';
import '../../work/start_time.dart';

/// Asks before a task's agent is stopped.
Future<void> askToStopTask(BuildContext context, {required VoidCallback onStop}) => openSheet(
  context,
  (_) => _StopSheet(
    'Stop this task?',
    'Its agent stops partway. Resume picks it up from there.',
    verb: 'Stop task',
    onStop: onStop,
  ),
);

/// Asks before all of a goal's agents are.
Future<void> askToStopGoal(
  BuildContext context,
  GoalStanding standing,
  MacStore mac, {
  required VoidCallback onStop,
}) => openSheet(
  context,
  (_) => _StopSheet('Stop all work?', stopGoalWords(standing, mac), verb: 'Stop all work', onStop: onStop),
);

/// What becomes of a goal once its agents stop.
String stopGoalWords(GoalStanding standing, MacStore mac) {
  final active = standing.goal.active, startAt = mac.startWords(standing.goal.startAt);
  final stops = switch (active) {
    1 => 'One agent stops partway',
    _ => '$active agents stop partway',
  };
  return switch (standing.stage) {
    GoalStage.part || GoalStage.scheduled || GoalStage.ready when startAt != null =>
      '$stops. The goal still starts at $startAt.',
    GoalStage.part || GoalStage.ready => '$stops. You can resume each task from its page.',
    GoalStage.review => '$stops. Continue picks them up again.',
    _ when standing.goal.paused => '$stops. Resume picks them up again.',
    _ => '$stops and the goal pauses. Resume picks them up again.',
  };
}

class _StopSheet extends StatelessWidget {
  const _StopSheet(this.title, this.words, {required this.verb, required this.onStop});

  final String title;
  final String words;
  final String verb;
  final VoidCallback onStop;

  @override
  Widget build(BuildContext context) => SheetFrame(
    title,
    id: 'stop',
    children: [
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: Space.gutter,
          children: [
            Words(words, TypeStyle.body, color: Palette.of(context).prose),
            Pill(
              verb,
              id: 'stop-now',
              look: PillLook.danger,
              onTap: () {
                Navigator.pop(context);
                onStop();
              },
            ),
          ],
        ),
      ),
    ],
  );
}
