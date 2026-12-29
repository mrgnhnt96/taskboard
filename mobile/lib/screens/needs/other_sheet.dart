import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/times.dart';
import '../../models/needs.dart' show ClosedHow;
import '../../models/shared.dart';
import '../../needs/matter.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../parts/undo_bar.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'form_sheet.dart';
import 'reply_files.dart';

/// The answers to a to-do other than Done. `didLeave` is told once it left the list.
Future<void> openOther(BuildContext context, Matter matter, {VoidCallback? didLeave}) {
  final frame = Frame.read(context);
  return openSheet(context, (_) => _OtherSheet(matter, frame, didLeave));
}

class _OtherSheet extends StatefulWidget {
  const _OtherSheet(this.matter, this.frame, this.didLeave);

  final Matter matter;
  final Frame frame;
  final VoidCallback? didLeave;

  @override
  State<_OtherSheet> createState() => _OtherSheetState();
}

class _OtherSheetState extends State<_OtherSheet> {
  var _isWaiting = false;

  /// In how many days it asks again.
  var _days = 1;

  void _close(ClosedHow how, String words) {
    final _OtherSheet(:matter, :frame, :didLeave) = widget;
    Navigator.pop(context);
    matter
        .close(
          how,
          then: (closed) {
            frame.offer(Undo(words, act: () => frame.needsDesk.closed.undo(closed, matter.mac)));
            didLeave?.call();
          },
        )
        .ignore();
  }

  @override
  Widget build(BuildContext context) {
    final matter = widget.matter;
    if (_isWaiting) return _waiting(context);
    return SheetFrame(
      'Another answer',
      id: 'other',
      children: [
        if (matter.can(Can.waiting))
          Choice(
            'Waiting on someone',
            id: 'waiting',
            glyph: Glyph.wait,
            leads: true,
            onTap: () => setState(() => _isWaiting = true),
          ),
        if (matter.can(Can.notNeeded))
          Choice(
            'Not needed',
            id: 'not-needed',
            glyph: Glyph.no,
            onTap: () => _close(ClosedHow.notNeeded, 'Marked not needed.'),
          ),
        if (matter.can(Can.cantDo))
          Choice(
            'I can’t do this',
            id: 'cannot-do',
            glyph: Glyph.stop,
            onTap: () => _close(ClosedHow.cantDo, 'An agent will look for another way.'),
          ),
      ],
    );
  }

  Widget _waiting(BuildContext context) {
    final matter = widget.matter, now = clock.now();
    DateTime day(int days) => DateTime(now.year, now.month, now.day + days);
    String two(int number) => '$number'.padLeft(2, '0');
    return FormSheet(
      'Waiting on someone',
      id: 'waiting',
      label: 'Who',
      words: matter.draft.who,
      missing: 'Say who it waits on.',
      verb: 'Save',
      back: () => setState(() => _isWaiting = false),
      onTyped: (who) => matter.draft = matter.draft.copyWith(who: who),
      onSave: () {
        final until = day(_days);
        return matter.wait('${until.year}-${two(until.month)}-${two(until.day)}');
      },
      more: [
        ReplyFiles(matter, padding: Sides.of(context) + const EdgeInsets.only(top: Space.item)),
        Padding(
          padding: Sides.of(context) + const EdgeInsets.only(top: Space.group),
          child: Semantics(
            header: true,
            child: Words('Ask me again', TypeStyle.label, color: Palette.of(context).prose),
          ),
        ),
        for (final (days, words) in [(1, 'Tomorrow'), (3, dayWords(day(3))), (7, 'Next ${dayWords(day(7))}')])
          Choice(
            words,
            id: 'again-$days',
            glyph: Glyph.clock,
            isChosen: _days == days,
            onTap: () => setState(() => _days = days),
          ),
      ],
    );
  }
}
