import 'package:flutter/widgets.dart';

import '../../api/act.dart';
import '../../frame/frame.dart';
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
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/start_time.dart';
import 'mac_pic.dart';

/// When each Mac works, and working on tonight.
class HoursSection extends StatelessWidget {
  const HoursSection({super.key});

  /// The hours they all work, when there's more than one and they work the same. One still being found isn't asked.
  static String? _shared(List<MacStore> macs) {
    if (macs.length < 2) return null;
    final spans = {
      for (final mac in macs)
        if (!mac.isUnseen)
          if (mac.mac?.hours case final hours? when hours.on) hours.span else null,
    };
    return spans.length == 1 ? spans.single : null;
  }

  @override
  Widget build(BuildContext context) {
    final macs = Frame.of(context).macs.all, shared = _shared(macs);
    return PageSection(
      id: 'three.hours',
      title: 'Work hours',
      titleId: 'three.hours.title',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (shared != null)
            Transform.translate(
              offset: const Offset(0, -Space.inside),
              child: Semantics(
                identifier: 'three.hours.same',
                container: true,
                child: Words(shared, TypeStyle.meta, color: Palette.of(context).faint),
              ),
            ),
          Semantics(
            identifier: 'three.hours.mac',
            container: true,
            explicitChildNodes: true,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                for (final mac in macs)
                  Semantics(
                    key: ValueKey(mac.id),
                    identifier: 'mac-${mac.id}',
                    container: true,
                    explicitChildNodes: true,
                    child: _Hours(mac, isOne: macs.length == 1, showsSpan: shared == null),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }
}

class _Hours extends StatefulWidget {
  const _Hours(this.mac, {required this.isOne, required this.showsSpan});

  final MacStore mac;

  /// There's no other, so it isn't named.
  final bool isOne;

  /// Its hours aren't said above for all of them.
  final bool showsSpan;

  @override
  State<_Hours> createState() => _HoursState();
}

class _HoursState extends State<_Hours> {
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

  void _choose(Mac about) => openSheet<void>(
    context,
    (context) => EachMinute(
      builder: (context, _) => SheetFrame(
        'Work until',
        id: 'work-until',
        children: [
          for (final until in WorkHours(widget.mac.mac ?? about, now: widget.mac.itsNow).choices)
            Choice(
              WorkHours.untilWords(until),
              id: 'until-${until.replaceFirst(':', '')}',
              glyph: Glyph.clock,
              onTap: () {
                Navigator.pop(context);
                if (mounted) _workUntil(until);
              },
            ),
        ],
      ),
    ),
  ).ignore();

  @override
  Widget build(BuildContext context) {
    final mac = widget.mac, name = Frame.of(context).macs.fullName(mac), about = mac.mac;
    const id = 'three.hours.mac.row';
    if (about == null) {
      return FactRow(
        name,
        id: id,
        picture: MacPic.of(context, mac),
        lines: [if (mac.isGone) mac.doing],
        under: mac.isGone ? null : const SkeletonLines([.7]),
      );
    }
    return EachMinute(
      builder: (context, _) => ListenableBuilder(
        listenable: _deed,
        builder: (context, _) {
          final hours = WorkHours(about, now: mac.itsNow), isOff = mac.isGone || _deed.doing != null;
          final facts = [?hours.finishing, if (widget.showsSpan) ?hours.span];
          final link = hours.isLonger
              ? LinkWords(
                  'Stop now',
                  id: 'stop-hours',
                  label: 'Stop $name now',
                  onTap: isOff ? null : () => _workUntil(null),
                )
              : hours.choices.isNotEmpty
              ? LinkWords(
                  'Work tonight',
                  id: 'work-tonight',
                  label: 'Work tonight on $name',
                  onTap: isOff ? null : () => _choose(about),
                )
              : null;
          return Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              if (widget.isOne)
                FactRow(hours.title, id: id, glyph: Glyph.clock, isTop: true, lines: facts, link: link)
              else
                FactRow(name, id: id, picture: MacPic.of(context, mac), lines: [hours.title, ...facts], link: link),
              if (_deed.failure case final failure?)
                Notice(
                  failure.words,
                  id: 'hours-failure',
                  tone: Tone.failed,
                  glyph: Glyph.stop,
                  actions: [LinkWords('Try again', id: 'hours-again', onTap: isOff ? null : _deed.again)],
                ),
            ],
          );
        },
      ),
    );
  }
}
