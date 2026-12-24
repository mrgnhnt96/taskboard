import 'package:flutter/widgets.dart';

import '../needs/held.dart';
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
  /// Claude plans it into a task or a goal.
  prompt('Prompt', Glyph.prompt),
  task('Task', Glyph.task),
  idea('Idea', Glyph.ideas),
  backlog('Backlog item', Glyph.backlog);

  const NewThing(this.title, this.glyph);

  final String title;
  final Glyph glyph;
}

/// Grows out of New, with what can be made.
class NewMenu extends StatefulWidget {
  const NewMenu(this.frame, {super.key, required this.from, required this.make});

  final Frame frame;

  /// The New button on the page. The one that closes the menu covers it.
  final GlobalKey from;
  final ValueChanged<NewThing> make;

  @override
  State<NewMenu> createState() => _NewMenuState();
}

class _NewMenuState extends State<NewMenu> with SingleTickerProviderStateMixin {
  late final _open = AnimationController(vsync: this, duration: Motion.spring.duration);

  /// How far New is from the right and bottom of the screen.
  Offset? _corner;

  @override
  void initState() {
    super.initState();
    widget.frame.addListener(_follow);
    _follow();
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    // It moves when the phone turns or the text grows.
    MediaQuery.of(context);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && widget.frame.isMenuOpen) setState(_find);
    });
  }

  @override
  void dispose() {
    widget.frame.removeListener(_follow);
    _open.dispose();
    super.dispose();
  }

  void _follow() {
    if (widget.frame.isMenuOpen) _find();
    (widget.frame.isMenuOpen ? _open.forward() : _open.reverse()).ignore();
  }

  void _find() {
    if (widget.from.currentContext?.findRenderObject() case final RenderBox box when box.hasSize) {
      final screen = MediaQuery.sizeOf(context), corner = box.localToGlobal(box.size.bottomRight(Offset.zero));
      _corner = Offset(screen.width - corner.dx, screen.height - corner.dy);
    }
  }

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
              right: _corner?.dx ?? room.right,
              bottom: _corner?.dy ?? room.bottom,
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
                                children: _lines(palette),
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

  /// What can be made, and then what's written for other projects than the one on the screen.
  List<Widget> _lines(Palette palette) {
    final frame = widget.frame, drafts = frame.drafts, here = frame.here;
    final own = {
      for (final thing in NewThing.values)
        thing: ?drafts.find(thing, here),
    };
    final others = [
      for (final draft in drafts.all)
        if (draft != own[draft.thing])
          if (draft.writing.spot case final spot? when frame.shown.any((mac) => mac.id == spot.mac)) (draft, spot),
    ];
    return [
      for (final thing in NewThing.values)
        _line(
          palette,
          id: 'new-${thing.name}',
          glyph: thing.glyph,
          title: thing.title,
          about: thing == NewThing.prompt && frame.shown.any((mac) => mac.plansTasks) ? 'Task or goal' : null,
          beside: own.containsKey(thing) ? 'Draft' : null,
          // VoiceOver starts at the first of them.
          isFirst: thing == NewThing.values.first,
          onTap: () => widget.make(thing),
        ),
      if (others.isNotEmpty)
        Container(
          height: 1,
          margin: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
          color: palette.divider,
        ),
      for (final (place, (draft, spot)) in others.indexed)
        _line(
          palette,
          id: 'draft-$place',
          glyph: draft.thing.glyph,
          title: '${draft.thing.title} draft',
          about: spot.project,
          onTap: () => frame.write(draft),
        ),
    ];
  }

  static const _widest = 176.0;

  Widget _line(
    Palette palette, {
    required String id,
    required Glyph glyph,
    required String title,
    required VoidCallback onTap,
    String? about,
    String? beside,
    bool isFirst = false,
  }) => Semantics(
    namesRoute: isFirst,
    child: Press(
      id: id,
      onTap: () {
        _close();
        onTap();
      },
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(glyph, color: palette.faint),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words(title, TypeStyle.strong, color: palette.text),
                  if (about != null)
                    ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: _widest),
                      child: Words(about, TypeStyle.meta, color: palette.faint),
                    ),
                ],
              ),
            ),
            if (beside != null) Words(beside, TypeStyle.meta, color: palette.faint),
          ],
        ),
      ),
    ),
  );
}
