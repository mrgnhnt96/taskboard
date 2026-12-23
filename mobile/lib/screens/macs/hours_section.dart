import 'package:flutter/widgets.dart';

import '../../api/act.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../macs/mac_words.dart';
import '../../models/mac.dart';
import '../../needs/deed.dart';
import '../../needs/doing.dart';
import '../../parts/buttons.dart';
import '../../parts/each_minute.dart';
import '../../parts/fact_row.dart';
import '../../parts/notice.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../work/start_time.dart';

/// When a Mac works, and working on tonight.
class HoursSection extends StatefulWidget {
  const HoursSection(this.mac, this.about, {super.key});

  final MacStore mac;
  final Mac about;

  @override
  State<HoursSection> createState() => _HoursSectionState();
}

class _HoursSectionState extends State<HoursSection> {
  final _deed = Deed();

  @override
  void dispose() {
    _deed.dispose();
    super.dispose();
  }

  void _workUntil(String? until) => _deed
      .ask(
        Doing.hours,
        Act.workToday(until: until),
        widget.mac,
        then: (_) {
          Haptic.sent.play();
          widget.mac.look().ignore();
        },
      )
      .ignore();

  void _choose() => openSheet<void>(
    context,
    (context) => EachMinute(
      builder: (context, _) => SheetFrame(
        'Work until',
        id: 'work-until',
        children: [
          for (final until in WorkHours(widget.mac.mac ?? widget.about, now: widget.mac.itsNow).choices)
            Choice(
              WorkHours.untilWords(until),
              id: 'until-${until.replaceFirst(':', '')}',
              glyph: Glyph.clock,
              onTap: () {
                Navigator.pop(context);
                _workUntil(until);
              },
            ),
        ],
      ),
    ),
  ).ignore();

  @override
  Widget build(BuildContext context) => PageSection(
    id: 'hours',
    title: 'Work hours',
    child: EachMinute(
      builder: (context, _) => ListenableBuilder(
        listenable: _deed,
        builder: (context, _) {
          final hours = WorkHours(widget.about, now: widget.mac.itsNow);
          final isOff = widget.mac.isGone || _deed.doing != null;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              FactRow(
                hours.title,
                id: 'hours-now',
                glyph: Glyph.clock,
                lines: hours.lines,
                link: hours.isLonger
                    ? LinkWords('Stop now', id: 'stop-hours', onTap: isOff ? null : () => _workUntil(null))
                    : null,
              ),
              if (_deed.failure case final failure?)
                Notice(
                  failure.words,
                  id: 'hours-failure',
                  tone: Tone.failed,
                  glyph: Glyph.stop,
                  actions: [LinkWords('Try again', id: 'hours-again', onTap: isOff ? null : _deed.again)],
                ),
              if (hours.choices.isNotEmpty)
                Padding(
                  padding: const EdgeInsets.only(top: Space.inside),
                  child: Pill('Work tonight', id: 'work-tonight', look: PillLook.raised, onTap: isOff ? null : _choose),
                ),
            ],
          );
        },
      ),
    ),
  );
}
