import 'package:flutter/widgets.dart';

import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// A row that's swiped to the left for the one thing that can be done with it. Its accessibility action does the same.
class Swiped extends StatefulWidget {
  const Swiped({
    super.key,
    required this.id,
    required this.words,
    required this.glyph,
    required this.open,
    required this.onTap,
    required this.child,
  });

  /// The row's own.
  final String id;
  final String words;
  final Glyph glyph;

  /// Which row is swiped, by its id: one at a time.
  final ValueNotifier<String?> open;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final Widget child;

  @override
  State<Swiped> createState() => _SwipedState();
}

class _SwipedState extends State<Swiped> with SingleTickerProviderStateMixin {
  static const _wide = 96.0;

  late final _out = AnimationController(vsync: this, duration: Motion.move.duration);

  @override
  void initState() {
    super.initState();
    widget.open.addListener(_follow);
  }

  @override
  void dispose() {
    widget.open.removeListener(_follow);
    _out.dispose();
    super.dispose();
  }

  void _follow() {
    if (widget.open.value != widget.id) _settle(isOpen: false);
  }

  void _settle({required bool isOpen}) {
    final to = isOpen ? 1.0 : 0.0;
    if (_out.value == to) return;
    Motion.isStill(context) ? _out.value = to : _out.animateTo(to, curve: Motion.move.curve).ignore();
  }

  void _drag(DragUpdateDetails now) {
    if (widget.open.value != widget.id) widget.open.value = widget.id;
    _out.value -= now.primaryDelta! / _wide;
  }

  void _let(DragEndDetails end) {
    final speed = end.primaryVelocity ?? 0;
    final isOpen = speed.abs() > 300 ? speed < 0 : _out.value > .5;
    _settle(isOpen: isOpen);
    if (!isOpen) widget.open.value = null;
  }

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), tone = palette.shades(Tone.idle);
    final right = Sides.of(context).right - Space.gutter;
    return GestureDetector(
      onHorizontalDragUpdate: _drag,
      onHorizontalDragEnd: _let,
      child: ClipRect(
        child: AnimatedBuilder(
          animation: _out,
          builder: (context, row) => Stack(
            children: [
              if (_out.value > 0)
                Positioned(
                  top: 0,
                  bottom: 0,
                  right: right,
                  width: _wide,
                  child: Press(
                    id: '${widget.id}-drop',
                    label: widget.words,
                    onTap: switch (widget.onTap) {
                      null => null,
                      final onTap => () {
                        widget.open.value = null;
                        onTap();
                      },
                    },
                    builder: (_, _) => ColoredBox(
                      color: tone.tint,
                      child: Column(
                        mainAxisAlignment: MainAxisAlignment.center,
                        spacing: Space.inside,
                        children: [
                          GlyphIcon(widget.glyph, size: 20, color: palette.text),
                          Words(widget.words, TypeStyle.metaStrong, color: palette.text, maxLines: 1),
                        ],
                      ),
                    ),
                  ),
                ),
              Transform.translate(
                offset: Offset(-_out.value * (_wide + right), 0),
                child: ColoredBox(color: palette.surface, child: row),
              ),
            ],
          ),
          child: widget.child,
        ),
      ),
    );
  }
}
