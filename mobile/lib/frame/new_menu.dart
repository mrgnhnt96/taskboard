import 'dart:math';

import 'package:flutter/widgets.dart';

import '../parts/press.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'dock.dart';
import 'frame.dart';

/// What can be added to the board.
enum NewThing {
  task('Task', Glyph.task),
  goal('Goal', Glyph.goals),
  idea('Idea', Glyph.ideas),
  backlog('Backlog item', Glyph.backlog);

  const NewThing(this.title, this.glyph);

  final String title;
  final Glyph glyph;
}

/// Grows out of New, with what can be made.
class NewMenu extends StatefulWidget {
  const NewMenu(this.frame, {super.key, required this.make});

  final Frame frame;
  final ValueChanged<NewThing> make;

  @override
  State<NewMenu> createState() => _NewMenuState();
}

class _NewMenuState extends State<NewMenu> with SingleTickerProviderStateMixin {
  late final _open = AnimationController(vsync: this, duration: Motion.spring.duration);

  @override
  void initState() {
    super.initState();
    widget.frame.addListener(_follow);
    _follow();
  }

  @override
  void dispose() {
    widget.frame.removeListener(_follow);
    _open.dispose();
    super.dispose();
  }

  void _follow() => (widget.frame.isMenuOpen ? _open.forward() : _open.reverse()).ignore();

  void _close() => widget.frame.isMenuOpen = false;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: _open,
    builder: (context, _) => _open.isDismissed ? const SizedBox.shrink() : _menu(context),
  );

  Widget _menu(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context), isOpen = widget.frame.isMenuOpen;
    final fade = CurvedAnimation(parent: _open, curve: const Interval(0, .67));
    final grow = Motion.isStill(context) ? 1.0 : .4 + .6 * Motion.spring.curve.transform(_open.value);
    return Semantics(
      identifier: 'new-menu',
      container: true,
      explicitChildNodes: true,
      scopesRoute: true,
      onDismiss: _close,
      child: IgnorePointer(
        ignoring: !isOpen,
        child: Stack(
          children: [
            Positioned.fill(
              child: GestureDetector(
                behavior: HitTestBehavior.opaque,
                excludeFromSemantics: true,
                onTap: _close,
                child: FadeTransition(
                  opacity: fade,
                  child: ColoredBox(color: Palette.media.withValues(alpha: .45)),
                ),
              ),
            ),
            Positioned(
              right: room.right,
              bottom: room.isShort ? max(Space.item, room.edges.bottom) : room.bottom,
              top: room.edges.top + Space.group,
              child: Column(
                mainAxisAlignment: MainAxisAlignment.end,
                crossAxisAlignment: CrossAxisAlignment.end,
                spacing: Space.item,
                children: [
                  Flexible(
                    child: FadeTransition(
                      opacity: fade,
                      child: Transform.scale(
                        scale: grow,
                        alignment: Alignment.bottomRight,
                        child: Container(
                          constraints: BoxConstraints(
                            minWidth: 220,
                            maxWidth: MediaQuery.sizeOf(context).width - room.left - room.right,
                          ),
                          clipBehavior: Clip.antiAlias,
                          decoration: BoxDecoration(
                            color: palette.raised,
                            borderRadius: BorderRadius.circular(Corner.sheet),
                          ),
                          child: SingleChildScrollView(
                            padding: const EdgeInsets.symmetric(vertical: Space.related),
                            child: IntrinsicWidth(
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.stretch,
                                mainAxisSize: MainAxisSize.min,
                                children: [for (final thing in NewThing.values) _line(thing, palette)],
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
                  NewButton(isOpen: isOpen),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _line(NewThing thing, Palette palette) => Semantics(
    // VoiceOver starts at the first of them.
    namesRoute: thing == NewThing.values.first,
    child: Press(
      id: 'new-${thing.name}',
      onTap: () {
        _close();
        widget.make(thing);
      },
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(thing.glyph, color: palette.faint),
            Expanded(child: Words(thing.title, TypeStyle.strong, color: palette.text)),
          ],
        ),
      ),
    ),
  );
}
