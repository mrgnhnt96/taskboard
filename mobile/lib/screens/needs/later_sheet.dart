import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../api/act.dart';
import '../../frame/frame.dart';
import '../../frame/times.dart';
import '../../models/work.dart';
import '../../needs/back.dart';
import '../../needs/matter.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../parts/undo_bar.dart';
import '../../store/contents.dart';
import '../../store/listing.dart';
import '../../theme/glyph.dart';
import 'more_rows.dart';

/// Asks until when to put it off. `didLeave` is told once it left the list.
Future<void> openLater(BuildContext context, Matter matter, {VoidCallback? didLeave}) {
  final frame = Frame.read(context);
  return openSheet(context, (_) => _LaterSheet(matter, frame, didLeave));
}

class _LaterSheet extends StatefulWidget {
  const _LaterSheet(this.matter, this.frame, this.didLeave);

  final Matter matter;
  final Frame frame;
  final VoidCallback? didLeave;

  @override
  State<_LaterSheet> createState() => _LaterSheetState();
}

class _LaterSheetState extends State<_LaterSheet> {
  late final Listing<GoalRow> _goals = widget.matter.mac.goals(GoalState.running);
  var _picksGoal = false;

  @override
  void dispose() {
    _goals.dispose();
    super.dispose();
  }

  /// `back` is when it comes back, as in `at 5:00 PM`.
  void _putOff(PutOff until, String back) {
    final matter = widget.matter, frame = widget.frame, didLeave = widget.didLeave;
    Navigator.pop(context);
    matter
        .putOff(
          until,
          then: () {
            frame.offer(Undo('Put off. Back $back.', act: matter.bringBack));
            didLeave?.call();
          },
        )
        .ignore();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _goals,
    builder: (context, _) {
      // It can't wait for the goal it holds up.
      final goals = [
        for (final goal in _goals.rows)
          if (goal.ref != widget.matter.goalRef) goal,
      ];
      return _picksGoal ? _which(goals) : _until(hasGoals: goals.isNotEmpty);
    },
  );

  Widget _until({required bool hasGoals}) {
    final now = clock.now(), tomorrow = widget.matter.mac.mac?.hours.tomorrow;
    return SheetFrame(
      'Put off until',
      id: 'later',
      children: [
        for (final (hours, words) in const [(1, '1 hour'), (3, '3 hours')])
          if (clockWords(now.add(Duration(hours: hours))) case final at)
            Choice(
              words,
              id: 'later-$hours',
              glyph: Glyph.clock,
              at: at,
              onTap: () => _putOff(PutOff.minutes(hours * 60), 'at $at'),
            ),
        Choice(
          'Tomorrow',
          id: 'later-tomorrow',
          glyph: Glyph.clock,
          at: tomorrow,
          onTap: () => _putOff(PutOff.tomorrow, tomorrow == null ? 'tomorrow' : 'tomorrow at $tomorrow'),
        ),
        Choice(
          'Until I’m back',
          id: 'later-back',
          glyph: Glyph.clock,
          onTap: () => _putOff(PutOff.back, 'when you are'),
        ),
        if (hasGoals)
          Choice(
            'After a goal finishes',
            id: 'later-goal',
            glyph: Glyph.goals,
            leads: true,
            onTap: () => setState(() => _picksGoal = true),
          ),
      ],
    );
  }

  Widget _which(List<GoalRow> goals) => SheetFrame(
    'After which goal',
    id: 'later-goals',
    back: () => setState(() => _picksGoal = false),
    children: [
      for (final goal in goals)
        Choice(
          goal.name,
          id: 'goal-${goal.ref}',
          glyph: Glyph.goals,
          about: goal.project,
          onTap: () => _putOff(PutOff.after(goal.ref), 'when ${goal.name} finishes'),
        ),
      if (_goals.hasMore) MoreRows(_goals.more, key: ValueKey(goals.length), child: const SkeletonRows(count: 1)),
    ],
  );
}
