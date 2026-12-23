import 'dart:math';

import 'package:flutter/foundation.dart';
import 'package:flutter/widgets.dart';

import '../native/camera.dart';
import '../native/phone.dart';
import '../parts/buttons.dart';
import '../parts/notice.dart';
import '../parts/word_field.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import 'connect_flow.dart';

/// Looks for the code on the Mac's screen.
class ScanBox extends StatefulWidget {
  const ScanBox(this.flow, {super.key});

  final ConnectFlow flow;

  @override
  State<ScanBox> createState() => _ScanBoxState();
}

class _ScanBoxState extends State<ScanBox> {
  CameraAccess? _access;
  final _link = TextEditingController();

  @override
  void initState() {
    super.initState();
    Camera.onCode = widget.flow.found;
    _ask().ignore();
  }

  Future<void> _ask() async {
    final access = await Camera.ask();
    if (mounted) setState(() => _access = access);
  }

  @override
  void dispose() {
    Camera.onCode = null;
    _link.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: Space.gutter,
    children: [
      Center(
        child: ConstrainedBox(
          constraints: BoxConstraints(maxWidth: Room.of(context).isShort ? 200 : 320),
          child: Semantics(
            identifier: 'camera',
            label: 'Camera, looking for the code on the Mac',
            image: true,
            container: true,
            excludeSemantics: true,
            child: AspectRatio(
              aspectRatio: 1,
              child: ClipRRect(
                borderRadius: BorderRadius.circular(Corner.sheet),
                child: ColoredBox(
                  color: Palette.media,
                  child: Stack(
                    fit: StackFit.expand,
                    children: [
                      if (_access == CameraAccess.allowed) const UiKitView(viewType: Camera.view),
                      const CustomPaint(painter: _Corners()),
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
      if (_access == CameraAccess.refused)
        Notice(
          'The camera is off for Taskboard.',
          id: 'camera-off',
          tone: Tone.failed,
          actions: [LinkWords('Open Settings', id: 'camera-settings', onTap: () => Phone.open(Phone.settings))],
        ),
      if (widget.flow.scanProblem case final problem?)
        Semantics(
          liveRegion: true,
          child: Notice(problem, id: 'scan-problem', tone: Tone.failed, glyph: Glyph.stop),
        ),
      // A simulator has no camera, so what works on the app gives it the link itself.
      if (kDebugMode && _access == CameraAccess.missing) ...[
        WordField(id: 'pair-link', label: 'Pairing link', hint: 'Pairing link', words: _link, isPlain: true),
        Align(
          alignment: Alignment.centerLeft,
          child: Pill('Use this link', id: 'pair-start', isSmall: true, onTap: () => widget.flow.found(_link.text.trim())),
        ),
      ],
    ],
  );
}

/// Marks where the code goes.
class _Corners extends CustomPainter {
  const _Corners();

  @override
  void paint(Canvas canvas, Size size) {
    final frame = (Offset.zero & size).deflate(size.width * .18), arm = frame.width * .25;
    const bend = 16.0;
    final corner = Path()
      ..moveTo(0, arm)
      ..lineTo(0, bend)
      ..arcToPoint(const Offset(bend, 0), radius: const Radius.circular(bend))
      ..lineTo(arm, 0);
    final paint = Paint()
      ..color = Palette.onMedia
      ..style = PaintingStyle.stroke
      ..strokeWidth = 3
      ..strokeCap = StrokeCap.round;
    for (final (place, at) in [frame.topLeft, frame.topRight, frame.bottomRight, frame.bottomLeft].indexed) {
      canvas
        ..save()
        ..translate(at.dx, at.dy)
        ..rotate(place * pi / 2)
        ..drawPath(corner, paint)
        ..restore();
    }
  }

  @override
  bool shouldRepaint(_Corners old) => false;
}

/// Feels a step that was taken.
void feel(ConnectStep step) => switch (step) {
  Finding() => Haptic.press.play(),
  Done() => Haptic.sent.play(),
  Failed() => Haptic.refused.play(),
  _ => null,
};
