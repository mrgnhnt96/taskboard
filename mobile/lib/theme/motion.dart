import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

/// How long something takes, and how it goes.
class Motion {
  const Motion._(this.duration, this.curve, {this.moves = false});

  static const press = Motion._(Duration(milliseconds: 80), Curves.easeOut);
  static const fade = Motion._(Duration(milliseconds: 160), Curves.linear);
  static const move = Motion._(Duration(milliseconds: 240), Cubic(.2, 0, 0, 1), moves: true);

  /// [move] with a little bounce.
  static const spring = Motion._(Duration(milliseconds: 240), Cubic(.3, 1.3, .5, 1), moves: true);
  static const recolour = Motion._(Duration(milliseconds: 320), Cubic(.2, 0, 0, 1));

  final Duration duration;
  final Curve curve;
  final bool moves;

  /// With Reduce Motion on, whatever moves fades instead.
  Motion on(BuildContext context) => moves && isStill(context) ? fade : this;

  static bool isStill(BuildContext context) =>
      MediaQuery.reduceMotionOf(context) || MediaQuery.disableAnimationsOf(context);

  /// Comes up a little while it fades in.
  static Widget rise(BuildContext context, Animation<double> animation, Widget child) {
    final faded = FadeTransition(opacity: animation, child: child);
    if (isStill(context)) return faded;
    return AnimatedBuilder(
      animation: animation,
      builder: (_, child) => Transform.translate(offset: Offset(0, 16 * (1 - animation.value)), child: child),
      child: faded,
    );
  }
}

/// What the owner feels. Each has one meaning everywhere.
enum Haptic {
  /// An answer, a tab or a Mac was chosen.
  choose(HapticFeedback.selectionClick),

  /// New, opening a sheet, a code that was found.
  press(HapticFeedback.lightImpact),

  /// The Mac has it.
  sent(HapticFeedback.successNotification),

  /// It didn't happen.
  refused(HapticFeedback.errorNotification);

  const Haptic(this._play);

  final Future<void> Function() _play;

  void play() => _play().ignore();
}
