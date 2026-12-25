import 'package:flutter/widgets.dart';

import '../../api/act.dart';
import '../../api/mac_error.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Asks before this phone forgets a Mac.
class LeaveSheet extends StatefulWidget {
  const LeaveSheet(this.mac, {super.key, required this.back});

  final MacStore mac;

  /// To the Mac's own sheet, which it took the place of.
  final VoidCallback back;

  @override
  State<LeaveSheet> createState() => _LeaveSheetState();
}

class _LeaveSheetState extends State<LeaveSheet> {
  var _isLeaving = false;

  /// The Mac is told when it can be reached, and forgotten either way.
  Future<void> _leave() async {
    final mac = widget.mac, frame = Frame.read(context), sheet = Navigator.of(context);
    setState(() => _isLeaving = true);
    if (!mac.isGone) {
      try {
        await mac.perform(Act.leave());
      } on MacError {
        // It can still be removed there.
      }
    }
    Haptic.sent.play();
    if (mounted) sheet.pop();
    await frame.macs.forget(mac.id);
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.mac,
    builder: (context, _) => SheetFrame(
      'Disconnect ${widget.mac.name}?',
      id: 'leave',
      over: widget.back,
      isHeard: true,
      isQuestion: true,
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: Space.gutter,
            children: [
              Words(
                'Its work leaves this iPhone and its alerts stop. To connect again, scan the code on the Mac.',
                TypeStyle.body,
                color: Palette.of(context).prose,
              ),
              // It never hears of this, and goes on sending.
              if (widget.mac.isGone)
                Notice(
                  'Can’t tell ${widget.mac.name} now. Remove this iPhone on the Mac too.',
                  id: 'cannot-tell',
                  tone: Tone.idle,
                ),
              ButtonRow([
                Pill('Cancel', id: 'leave-not', onTap: widget.back),
                Pill('Disconnect', id: 'leave-now', look: PillLook.danger, onTap: _isLeaving ? null : _leave),
              ]),
            ],
          ),
        ),
      ],
    ),
  );
}
