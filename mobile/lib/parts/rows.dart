import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/said.dart';
import '../theme/type_style.dart';
import 'press.dart';

/// The room at the sides of a row: the page's gutter, and the rail when there is one.
class Sides extends InheritedWidget {
  const Sides({super.key, required this.left, required this.right, required super.child});

  final double left;
  final double right;

  static EdgeInsets of(BuildContext context) {
    final sides = context.dependOnInheritedWidgetOfExactType<Sides>();
    return EdgeInsets.only(left: sides?.left ?? Space.gutter, right: sides?.right ?? Space.gutter);
  }

  /// One of two columns: only its outer side keeps clear of the edge.
  static Widget column(BuildContext context, {required bool isFirst, required Widget child}) {
    final sides = of(context);
    return Expanded(
      child: Sides(
        left: isFirst ? sides.left : Space.gutter,
        right: isFirst ? Space.gutter : sides.right,
        child: child,
      ),
    );
  }

  @override
  bool updateShouldNotify(Sides old) => old.left != left || old.right != right;
}

/// Keeps [child] off the page's sides, however far inside the page they're set.
class InSides extends StatelessWidget {
  const InSides({super.key, this.more = EdgeInsets.zero, required this.child});

  final EdgeInsets more;
  final Widget child;

  @override
  Widget build(BuildContext context) => Padding(padding: Sides.of(context) + more, child: child);
}

/// One thing in a list: what kind it is, its title, and what's known of it. Rows are set apart by space, never boxed.
class ItemRow extends StatelessWidget {
  const ItemRow({
    super.key,
    required this.id,
    required this.glyph,
    required this.tone,
    this.picture,
    required this.title,
    this.about,
    this.where,
    this.under,
    this.onTap,
    this.hint,
    this.actions,
    this.isOneLine = false,
  });

  /// Its kind and its reference on the board, as in `goal-G3`.
  final String id;
  final Glyph glyph;
  final Tone tone;

  /// In the place of the glyph.
  final Widget? picture;
  final String title;

  /// Its state, and what it's about.
  final About? about;

  /// The project, and the Mac when there are several.
  final String? where;
  final Widget? under;
  final VoidCallback? onTap;

  /// For VoiceOver: what opening it does, and what a swipe does.
  final String? hint;
  final Map<String, VoidCallback>? actions;

  /// Only the title and its state beside it, where the keyboard leaves little height.
  final bool isOneLine;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isLarge = Room.of(context).isLargeText;
    Widget row(bool isPressed) => Container(
      color: isPressed ? palette.sunken : null,
      constraints: isOneLine ? const BoxConstraints(minHeight: Measure.hit) : null,
      padding: Sides.of(context) + EdgeInsets.symmetric(vertical: isOneLine ? Space.inside : Space.item),
      child: Row(
        crossAxisAlignment: isOneLine ? CrossAxisAlignment.center : CrossAxisAlignment.start,
        children: [
          picture ?? GlyphIcon(glyph, color: palette.shades(tone).color, line: TypeStyle.strong),
          const SizedBox(width: Space.item),
          if (isOneLine) ...[
            Expanded(flex: 3, child: Words(title, TypeStyle.strong, color: palette.text, maxLines: 1)),
            if (about case final about?) ...[
              const SizedBox(width: Space.item),
              Expanded(
                flex: 2,
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Words.rich(about.span(palette), TypeStyle.meta, color: palette.prose, maxLines: 1),
                ),
              ),
            ],
          ] else
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words(title, TypeStyle.strong, color: palette.text, maxLines: isLarge ? null : 3),
                  if (about case final about?)
                    Words.rich(about.span(palette), TypeStyle.meta, color: palette.prose, maxLines: isLarge ? null : 2),
                  if (where case final where? when where.isNotEmpty) Words(where, TypeStyle.meta, color: palette.faint),
                  ?under,
                ],
              ),
            ),
          if (onTap != null) const SizedBox(width: Space.item + 16),
        ],
      ),
    );
    if (onTap == null) {
      return MergeSemantics(child: Semantics(identifier: id, container: true, child: row(false)));
    }
    return Press(
      id: id,
      onTap: onTap,
      hint: hint,
      actions: actions,
      builder: (_, isPressed) => Stack(
        children: [
          row(isPressed),
          Positioned(
            top: 0,
            bottom: 0,
            right: Sides.of(context).right,
            child: Center(child: GlyphIcon(Glyph.go, size: 16, color: palette.faint)),
          ),
        ],
      ),
    );
  }
}

/// Something that has to be so, or to be done, and how.
class NeededRow extends StatelessWidget {
  const NeededRow(this.title, {super.key, required this.glyph, required this.how});

  final String title;
  final Glyph glyph;
  final String how;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return MergeSemantics(
      child: Padding(
        padding: const EdgeInsets.symmetric(vertical: Space.item),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.item,
          children: [
            GlyphIcon(glyph, color: palette.faint, line: TypeStyle.strong),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words(title, TypeStyle.strong, color: palette.text),
                  Words(how, TypeStyle.meta, color: palette.faint),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A state in its own colour, and what it's about.
class About {
  const About(this.state, {this.tone = Tone.plain, this.rest, this.where});

  final String? state;
  final Tone tone;
  final String? rest;

  /// The project and the Mac, when they fit beside the state.
  final String? where;

  TextSpan span(Palette palette) => TextSpan(
    children: [
      if (state case final state?)
        TextSpan(
          text: state,
          style: TextStyle(
            fontWeight: FontWeight.w500,
            color: tone == Tone.plain || tone == Tone.idle ? palette.faint : palette.shades(tone).color,
          ),
        ),
      if (rest case final rest? when rest.isNotEmpty) ...[
        if (state != null) const TextSpan(text: ' · '),
        Said.spanOf(rest, TypeStyle.meta),
      ],
      if (where case final where? when where.isNotEmpty)
        TextSpan(
          text: state == null ? where : ' · $where',
          style: TextStyle(color: palette.faint),
        ),
    ],
  );
}

class GroupHeading extends StatelessWidget {
  const GroupHeading(this.title, {super.key, this.count, this.above = Space.group});

  final String title;
  final int? count;
  final double above;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Padding(
      padding: Sides.of(context) + EdgeInsets.only(top: above, bottom: Space.inside),
      child: MergeSemantics(
        child: Semantics(
          header: true,
          child: Words.rich(
            TextSpan(
              text: title,
              children: [
                if (count case final count?)
                  TextSpan(
                    text: '  $count',
                    style: TextStyle(fontWeight: FontWeight.w400, color: palette.faint),
                  ),
              ],
            ),
            TypeStyle.bold,
            color: palette.text,
          ),
        ),
      ),
    );
  }
}

/// What a list says when there's nothing in it.
class QuietBlock extends StatelessWidget {
  const QuietBlock(this.title, {super.key, this.text, this.id = 'empty'});

  final String title;
  final String? text;
  final String id;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Padding(
      padding: Sides.of(context) + const EdgeInsets.only(top: Space.section, bottom: Space.group),
      child: MergeSemantics(
        child: Semantics(
          identifier: id,
          container: true,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: Space.related,
            children: [
              Words(title, TypeStyle.title, color: palette.text),
              if (text case final text?) Words(text, TypeStyle.body, color: palette.prose),
            ],
          ),
        ),
      ),
    );
  }
}

/// Where rows will be, while the first read is on.
class SkeletonRows extends StatelessWidget {
  const SkeletonRows({super.key, this.count = 5});

  final int count;

  @override
  Widget build(BuildContext context) => _Breathing(
    child: Column(
      children: [
        for (var place = 0; place < count; place++)
          Padding(
            padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.item),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const SizedBox(width: Measure.icon, child: _Bar(Measure.icon, 1)),
                const SizedBox(width: Space.item),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: Space.related,
                    children: [_Bar(20, place.isEven ? .8 : .62), const _Bar(16, .42)],
                  ),
                ),
              ],
            ),
          ),
      ],
    ),
  );
}

/// Where a few lines under a title will be. `shares` say how much of the width each takes.
class SkeletonLines extends StatelessWidget {
  const SkeletonLines(this.shares, {super.key});

  final List<double> shares;

  @override
  Widget build(BuildContext context) => _Breathing(
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final share in shares) Padding(padding: const EdgeInsets.symmetric(vertical: 6), child: _Bar(16, share)),
      ],
    ),
  );
}

class _Bar extends StatelessWidget {
  const _Bar(this.height, this.share);

  final double height;
  final double share;

  @override
  Widget build(BuildContext context) => FractionallySizedBox(
    widthFactor: share,
    child: Container(
      height: height,
      decoration: BoxDecoration(color: Palette.of(context).sunken, borderRadius: BorderRadius.circular(Corner.tag)),
    ),
  );
}

class _Breathing extends StatefulWidget {
  const _Breathing({required this.child});

  final Widget child;

  @override
  State<_Breathing> createState() => _BreathingState();
}

class _BreathingState extends State<_Breathing> with SingleTickerProviderStateMixin {
  late final _breath = AnimationController(vsync: this, duration: const Duration(milliseconds: 1400));

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    Motion.isStill(context) ? _breath.stop() : _breath.repeat(reverse: true);
  }

  @override
  void dispose() {
    _breath.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'loading',
    label: 'Loading',
    container: true,
    child: FadeTransition(
      opacity: _breath.drive(Tween(begin: 1.0, end: .5).chain(CurveTween(curve: Curves.easeInOut))),
      child: widget.child,
    ),
  );
}
