import 'dart:math';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'notice.dart';
import 'press.dart';

enum PillLook {
  /// The one main action of a section.
  main,
  quiet,

  /// On a header's or a page's own colour, where the usual grey wouldn't show.
  raised,

  /// What can't be taken back.
  danger,
}

/// A button. One [PillLook.main] in each section of a screen; the rest are quiet.
class Pill extends StatelessWidget {
  const Pill(
    this.words, {
    super.key,
    required this.id,
    required this.onTap,
    this.look = PillLook.quiet,
    this.glyph,
    this.label,
    this.hint,
    this.isSmall = false,
    this.isInBar = false,
  }) : isRound = false,
       count = 0;

  /// Only an icon, beside the others.
  const Pill.round(
    Glyph this.glyph, {
    super.key,
    required this.id,
    required String this.label,
    required this.onTap,
    this.count = 0,
  }) : words = '',
       look = PillLook.quiet,
       hint = null,
       isSmall = false,
       isInBar = false,
       isRound = true;

  final String words;
  final String id;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final PillLook look;
  final Glyph? glyph;

  /// What VoiceOver says instead of the words.
  final String? label;

  /// For VoiceOver: what a press does, or asks for.
  final String? hint;

  /// As wide as its words, and less high.
  final bool isSmall;

  /// Its words get no larger than a bar has room for.
  final bool isInBar;
  final bool isRound;

  /// How many there are of what it adds, on its corner.
  final int count;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isEnabled = onTap != null, isMain = look == PillLook.main;
    final color = !isEnabled
        ? palette.faint
        : isMain
        ? Palette.onPrimary
        : look == PillLook.danger
        ? palette.failed.onTint
        : palette.text;
    return Press(
      id: id,
      onTap: onTap,
      label: label,
      hint: hint,
      scale: .97,
      corner: Measure.button / 2,
      builder: (_, isPressed) => _Counted(
        count,
        child: Container(
          constraints: BoxConstraints(
            minHeight: isSmall ? Measure.hit : Measure.button,
            minWidth: isRound ? Measure.button : 0,
          ),
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
          decoration: BoxDecoration(
            // A pill until the words take a second line.
            borderRadius: BorderRadius.circular(Measure.button / 2),
            border: isEnabled ? null : Border.all(color: palette.outline),
            color: !isEnabled
                ? null
                : switch (look) {
                    PillLook.main => isPressed ? palette.primaryPressed : palette.primary,
                    PillLook.quiet => palette.sunken,
                    PillLook.raised => palette.raised,
                    PillLook.danger => palette.failed.tint,
                  },
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            mainAxisAlignment: MainAxisAlignment.center,
            spacing: Space.related,
            children: [
              if (glyph case final glyph?) GlyphIcon(glyph, size: isRound ? 24 : 20, color: color),
              if (!isRound)
                Flexible(
                  child: Words(
                    words,
                    isSmall ? TypeStyle.metaStrong : TypeStyle.strong,
                    color: color,
                    align: TextAlign.center,
                    most: isInBar ? _mostInBar : null,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

/// A number on a button's corner, when there is one.
class _Counted extends StatelessWidget {
  const _Counted(this.count, {required this.child});

  static const _high = 20.0;

  final int count;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (count == 0) return child;
    final palette = Palette.of(context);
    return Stack(
      clipBehavior: Clip.none,
      children: [
        child,
        Positioned(
          top: -4,
          right: -4,
          child: Container(
            constraints: const BoxConstraints(minWidth: _high, minHeight: _high),
            padding: const EdgeInsets.symmetric(horizontal: Space.inside),
            decoration: BoxDecoration(color: palette.text, borderRadius: BorderRadius.circular(_high)),
            child: Center(
              widthFactor: 1,
              heightFactor: 1,
              child: Words('$count', TypeStyle.metaStrong, color: palette.surface, most: 12),
            ),
          ),
        ),
      ],
    );
  }
}

/// One of a few choices beside each other. The one that's on has a tick.
class ChoiceChip extends StatelessWidget {
  const ChoiceChip(this.words, {super.key, required this.id, required this.isChosen, required this.onTap});

  final String words;
  final String id;
  final bool isChosen;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: id,
      isChosen: isChosen,
      scale: .97,
      corner: Measure.hit / 2,
      onTap: () {
        Haptic.choose.play();
        onTap();
      },
      builder: (_, _) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.item, vertical: Space.inside),
        decoration: BoxDecoration(
          color: palette.raised,
          borderRadius: BorderRadius.circular(Measure.hit / 2),
          border: Border.all(color: isChosen ? palette.primary : palette.outline, width: isChosen ? 2 : 1),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: Space.inside,
          children: [
            if (isChosen) GlyphIcon(Glyph.tick, size: 16, color: palette.primary),
            Flexible(child: Words(words, TypeStyle.metaStrong, color: palette.text)),
          ],
        ),
      ),
    );
  }
}

/// Picks what a page is about, on the page's own colour.
class BarPill extends StatelessWidget {
  const BarPill(
    this.words, {
    super.key,
    required this.id,
    required this.onTap,
    this.glyph,
    this.label,
    this.picks = true,
  });

  /// Only the icon shows without them.
  final String? words;
  final String id;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final Glyph? glyph;
  final String? label;

  /// It opens choices, which an arrow says.
  final bool picks;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), color = onTap == null ? palette.faint : palette.text;
    return Press(
      id: id,
      onTap: onTap,
      label: label,
      scale: .97,
      corner: Measure.hit / 2,
      builder: (_, _) => Container(
        constraints: const BoxConstraints(minWidth: Measure.hit, minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.item),
        decoration: BoxDecoration(
          color: palette.raised.withValues(alpha: .72),
          borderRadius: BorderRadius.circular(Measure.hit / 2),
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          mainAxisAlignment: MainAxisAlignment.center,
          spacing: Space.related,
          children: [
            if (glyph case final glyph?) GlyphIcon(glyph, size: 20, color: color),
            if (words case final words?)
              Flexible(
                child: Words(words, TypeStyle.metaStrong, color: color, maxLines: 1, most: _mostInBar),
              ),
            if (words != null && picks) GlyphIcon(Glyph.down, size: 16, color: color),
          ],
        ),
      ),
    );
  }
}

/// The largest the words in a bar get: at twice the usual size there's no room for more.
const _mostInBar = 22.0;

/// Words that do something, in a notice or under a text. They're the size of the text they stand with.
class LinkWords extends StatelessWidget {
  const LinkWords(
    this.words, {
    super.key,
    required this.id,
    required this.onTap,
    this.color,
    this.glyph,
    this.isInBar = false,
    this.isFlush = false,
    this.label,
  });

  final Glyph? glyph;
  final String words;
  final String id;
  final VoidCallback? onTap;
  final Color? color;
  final bool isInBar;

  /// Whether its first letter stands under the words above it.
  final bool isFlush;

  /// What VoiceOver says instead, when the words need the ones around them.
  final String? label;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isInNotice = context.findAncestorWidgetOfExactType<Notice>() != null;
    return Press(
      id: id,
      label: label,
      onTap: onTap,
      corner: Corner.tag,
      builder: (_, isPressed) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: EdgeInsets.only(left: isFlush ? 0 : Space.related, right: Space.related),
        child: Align(
          widthFactor: 1,
          heightFactor: 1,
          alignment: Alignment.centerLeft,
          child: Opacity(
            opacity: isPressed ? .6 : 1,
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: Space.related,
              children: [
                if (glyph case final glyph?)
                  GlyphIcon(glyph, size: 20, color: onTap == null ? palette.faint : color ?? palette.link),
                Flexible(
                  child: Words(
                    words,
                    isInNotice ? TypeStyle.metaStrong : TypeStyle.strong,
                    color: onTap == null ? palette.faint : color ?? palette.link,
                    most: isInBar ? _mostInBar : null,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

/// Only an icon, with a name for VoiceOver.
class GlyphButton extends StatelessWidget {
  const GlyphButton(
    this.glyph, {
    super.key,
    required this.id,
    required this.label,
    required this.onTap,
    this.size = 24,
  });

  final Glyph glyph;
  final String id;
  final String label;
  final VoidCallback? onTap;
  final double size;

  @override
  Widget build(BuildContext context) => Press(
    id: id,
    label: label,
    onTap: onTap,
    scale: .94,
    corner: Measure.hit / 2,
    builder: (_, _) => SizedBox.square(
      dimension: Measure.hit,
      child: Center(child: GlyphIcon(glyph, size: size)),
    ),
  );
}

/// Buttons side by side over the whole width, the main one widest, or under each other when they don't fit.
class ButtonRow extends MultiChildRenderObjectWidget {
  const ButtonRow(this.pills, {super.key}) : super(children: pills);

  final List<Pill> pills;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderButtonRow(_shares);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderButtonRow).shares = _shares;

  List<int> get _shares => [
    for (final pill in pills)
      pill.isRound
          ? 0
          : pill.look == PillLook.main
          ? 2
          : 1,
  ];
}

class _ButtonRowData extends ContainerBoxParentData<RenderBox> {}

class _RenderButtonRow extends RenderBox
    with
        ContainerRenderObjectMixin<RenderBox, _ButtonRowData>,
        RenderBoxContainerDefaultsMixin<RenderBox, _ButtonRowData> {
  _RenderButtonRow(this._shares);

  static const _gap = Space.related;

  List<int> _shares;
  set shares(List<int> shares) {
    _shares = shares;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _ButtonRowData) child.parentData = _ButtonRowData();
  }

  /// The first and the last of each row. They all go in one when they fit, or else under each other, with a round one
  /// beside the next.
  List<(int, int)> _rows(List<double> widths, double room) {
    double needs(int from, int to) =>
        widths.sublist(from, to + 1).fold(_gap * (to - from), (sum, width) => sum + width);
    final last = widths.length - 1;
    if (needs(0, last) <= room) return [(0, last)];
    final rows = <(int, int)>[];
    var from = 0;
    for (var place = 0; place <= last; place++) {
      if (_shares[place] == 0 && place < last && needs(from, place + 1) <= room) continue;
      rows.add((from, place));
      from = place + 1;
    }
    return rows;
  }

  Size _layOut(double room, Size Function(RenderBox, BoxConstraints) layOut, {bool isDry = false}) {
    final children = getChildrenAsList();
    if (children.isEmpty) return Size(room, 0);
    final widths = [for (final child in children) child.getMaxIntrinsicWidth(double.infinity).ceilToDouble()];
    var y = 0.0;
    for (final (from, to) in _rows(widths, room)) {
      var x = 0.0, height = 0.0, shares = 0, left = room - _gap * (to - from);
      for (var place = from; place <= to; place++) {
        shares += _shares[place];
        left -= widths[place];
      }
      final wide = [
        for (var place = from; place <= to; place++)
          from == to && children.length > 1 ? room : widths[place] + left * _shares[place] / max(1, shares),
      ];
      for (final (place, width) in wide.indexed) {
        height = max(height, children[from + place].getMinIntrinsicHeight(width));
      }
      for (final (place, width) in wide.indexed) {
        final child = children[from + place];
        layOut(child, BoxConstraints.tightFor(width: width, height: height));
        if (!isDry) (child.parentData! as _ButtonRowData).offset = Offset(x, y);
        x += width + _gap;
      }
      y += height + _gap;
    }
    return Size(room, y - _gap);
  }

  @override
  void performLayout() => size = constraints.constrain(
    _layOut(constraints.maxWidth, (child, constraints) {
      child.layout(constraints, parentUsesSize: true);
      return child.size;
    }),
  );

  @override
  Size computeDryLayout(BoxConstraints constraints) => constraints.constrain(
    _layOut(constraints.maxWidth, (child, constraints) => child.getDryLayout(constraints), isDry: true),
  );

  @override
  double computeMinIntrinsicHeight(double width) => getDryLayout(BoxConstraints(maxWidth: width)).height;

  @override
  double computeMaxIntrinsicHeight(double width) => computeMinIntrinsicHeight(width);

  @override
  double computeMinIntrinsicWidth(double height) =>
      getChildrenAsList().fold(0, (most, child) => max(most, child.getMinIntrinsicWidth(double.infinity)));

  @override
  double computeMaxIntrinsicWidth(double height) => getChildrenAsList().fold(
    _gap * max(0, childCount - 1),
    (sum, child) => sum + child.getMaxIntrinsicWidth(double.infinity),
  );

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) => defaultPaint(context, offset);
}
