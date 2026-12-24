import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'press.dart';
import 'rows.dart';

/// A switch on a line from edge to edge.
class OptionRow extends StatelessWidget {
  const OptionRow({
    super.key,
    required this.glyph,
    required this.label,
    required this.id,
    required this.onTap,
    required this.isOn,
  });

  final Glyph glyph;
  final String label;
  final String id;

  /// Null while it can't be changed.
  final VoidCallback? onTap;
  final bool isOn;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context), canTap = onTap != null;
    return MergeSemantics(
      child: Semantics(
        toggled: isOn,
        child: Press(
          id: id,
          label: label,
          onTap: !canTap
              ? null
              : () {
                  Haptic.choose.play();
                  onTap!();
                },
          builder: (_, isPressed) => Container(
            color: isPressed ? palette.sunken : null,
            constraints: BoxConstraints(minHeight: room.isShort ? Measure.hit : Measure.button),
            padding: Sides.of(context) + EdgeInsets.symmetric(vertical: room.isShort ? 0 : Space.related),
            child: Row(
              spacing: Space.item,
              children: [
                GlyphIcon(glyph, color: palette.faint),
                Expanded(child: Words(label, TypeStyle.body, color: canTap ? palette.text : palette.faint)),
                Opacity(opacity: canTap ? 1 : .5, child: _Switch(isOn: isOn)),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

class _Switch extends StatelessWidget {
  const _Switch({required this.isOn});

  final bool isOn;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), motion = Motion.isStill(context) ? Duration.zero : Motion.spring.duration;
    return AnimatedContainer(
      duration: Motion.fade.duration,
      width: 52,
      height: 32,
      padding: const EdgeInsets.all(3),
      decoration: BoxDecoration(
        color: isOn ? palette.primary : palette.outline,
        borderRadius: BorderRadius.circular(16),
      ),
      child: AnimatedAlign(
        duration: motion,
        curve: Motion.spring.curve,
        alignment: isOn ? Alignment.centerRight : Alignment.centerLeft,
        child: const SizedBox.square(
          dimension: 26,
          child: DecoratedBox(
            decoration: BoxDecoration(color: Palette.onPrimary, shape: BoxShape.circle),
          ),
        ),
      ),
    );
  }
}
