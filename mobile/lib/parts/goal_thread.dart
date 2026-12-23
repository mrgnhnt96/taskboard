import 'dart:math';

import 'package:flutter/widgets.dart';

import '../models/work.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';

enum Segment { done, running, current, failed, waiting }

/// A goal as a line of its tasks: one segment each, and the one that matters now is taller. What's around it says how
/// far the goal is, so VoiceOver skips it.
class GoalThread extends StatefulWidget {
  const GoalThread(this.segments, {super.key, required this.tone, this.height = 14});

  GoalThread.of(GoalRow goal, {super.key, required this.tone, this.height = 12}) : segments = segmentsOf(goal);

  final List<Segment> segments;
  final Tone tone;
  final double height;

  /// The counts may overlap: what's furthest along is drawn first, and there are never more than there are tasks.
  static List<Segment> segmentsOf(GoalRow goal) {
    final total = max(goal.total, 0);
    return [
      for (final (segment, count) in [
        (Segment.done, goal.done),
        (Segment.running, goal.active),
        (Segment.current, goal.needs),
        (Segment.failed, goal.failed),
        (Segment.waiting, total),
      ])
        for (var i = 0; i < min(max(count, 0), total); i++) segment,
    ].take(total).toList();
  }

  @override
  State<GoalThread> createState() => _GoalThreadState();
}

class _GoalThreadState extends State<GoalThread> with TickerProviderStateMixin {
  late final _run = AnimationController(vsync: this, duration: const Duration(milliseconds: 1600));
  late final _change = AnimationController(vsync: this, duration: Motion.spring.duration, value: 1);
  late var _before = widget.segments;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _keepRunning();
  }

  @override
  void didUpdateWidget(GoalThread old) {
    super.didUpdateWidget(old);
    if (old.segments.length == widget.segments.length && !_isSame(old.segments, widget.segments)) {
      _before = old.segments;
      if (!Motion.isStill(context)) _change.forward(from: 0).ignore();
    }
    _keepRunning();
  }

  static bool _isSame(List<Segment> one, List<Segment> other) {
    for (final (place, segment) in one.indexed) {
      if (other[place] != segment) return false;
    }
    return true;
  }

  void _keepRunning() {
    final runs = widget.segments.contains(Segment.running) && !Motion.isStill(context);
    if (runs == _run.isAnimating) return;
    runs ? _run.repeat().ignore() : _run.stop();
  }

  @override
  void dispose() {
    _run.dispose();
    _change.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => RepaintBoundary(
    child: CustomPaint(
      size: Size(double.infinity, widget.height),
      painter: _ThreadPainter(
        before: _before.length == widget.segments.length ? _before : widget.segments,
        segments: widget.segments,
        palette: Palette.of(context),
        tone: widget.tone,
        change: _change,
        run: Motion.isStill(context) ? null : _run,
      ),
    ),
  );
}

class _ThreadPainter extends CustomPainter {
  _ThreadPainter({
    required this.before,
    required this.segments,
    required this.palette,
    required this.tone,
    required this.change,
    required this.run,
  }) : super(repaint: Listenable.merge([change, run]));

  final List<Segment> before;
  final List<Segment> segments;
  final Palette palette;
  final Tone tone;
  final Animation<double> change;

  /// Null with Reduce Motion on.
  final Animation<double>? run;

  double _height(Segment segment, double most) => switch (segment) {
    Segment.current => most,
    Segment.running || Segment.failed => min(8, most),
    _ => 4,
  };

  @override
  void paint(Canvas canvas, Size size) {
    if (segments.isEmpty) return;
    final isMany = segments.length > 24, gap = isMany ? 1.0 : 2.0, wide = isMany ? 4.0 : 2.0;
    final now = Motion.spring.curve.transform(change.value);
    double between(double from, double to) => from + (to - from) * now;
    double share(Segment segment) => segment == Segment.current ? wide : 1;
    final shares = [
      for (final (place, segment) in segments.indexed) between(share(before[place]), share(segment)),
    ];
    final whole = shares.fold(0.0, (sum, share) => sum + share);
    final room = max(0.0, size.width - gap * (segments.length - 1));
    var x = 0.0;
    for (final (place, segment) in segments.indexed) {
      final width = room * shares[place] / whole;
      final height = between(_height(before[place], size.height), _height(segment, size.height));
      final box = Rect.fromLTWH(x, size.height - height, width, height);
      x += width + gap;
      if (segment == Segment.waiting) {
        canvas.drawRect(
          box.deflate(.5),
          Paint()
            ..color = palette.outline
            ..style = PaintingStyle.stroke,
        );
        continue;
      }
      canvas.drawRect(
        box,
        Paint()
          ..color = switch (segment) {
            Segment.done => palette.done.color,
            Segment.running => palette.working.color,
            Segment.failed => palette.failed.color,
            _ => palette.shades(tone).color,
          },
      );
      if (run case final run? when segment == Segment.running) {
        final light = Rect.fromLTWH(box.left + width * (run.value * 1.4 - .4), box.top, width * .4, height);
        canvas.drawRect(light.intersect(box), Paint()..color = palette.raised.withValues(alpha: .55));
      }
    }
  }

  @override
  bool shouldRepaint(_ThreadPainter old) =>
      old.segments != segments || old.palette != palette || old.tone != tone || old.run != run;
}
