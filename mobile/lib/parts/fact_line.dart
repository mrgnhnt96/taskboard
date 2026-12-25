import 'dart:math';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'press.dart';

/// One of the facts in a [FactLine] that opens something.
class FactLink {
  const FactLink(this.fact, {required this.id, required this.label, required this.onTap});

  /// Its words, as they are in the line.
  final String fact;
  final String id;

  /// What VoiceOver says for it, after it has read the line.
  final String label;
  final VoidCallback onTap;
}

/// Short facts in one text, as `G3 · webapp`, with a link in it. A finger needs more height than a line has, so the link
/// takes it from the room around the line, and nothing moves for it.
class FactLine extends StatefulWidget {
  const FactLine(this.facts, {super.key, required this.id, required this.link, required this.room});

  static const between = ' · ';

  final String facts;
  final String id;
  final FactLink link;

  /// What's empty above and under the line.
  final EdgeInsets room;

  @override
  State<FactLine> createState() => _FactLineState();
}

class _FactLineState extends State<FactLine> {
  var _isPressed = false;

  @override
  Widget build(BuildContext context) {
    final FactLine(:facts, :link, :room) = widget;
    final palette = Palette.of(context);
    // A whole fact, not letters of the one before it.
    final start = '${FactLine.between}$facts'.indexOf('${FactLine.between}${link.fact}'), end = start + link.fact.length;
    assert(start >= 0, '“${link.fact}” isn’t in “$facts”');
    return _LinkOver(
      letters: TextSelection(baseOffset: start, extentOffset: end),
      room: room,
      line: Semantics(
        identifier: widget.id,
        container: true,
        child: Words.rich(
          TextSpan(
            children: [
              TextSpan(text: facts.substring(0, start)),
              TextSpan(
                text: link.fact,
                style: TextStyle(
                  color: _isPressed ? palette.link.withValues(alpha: .6) : palette.link,
                  fontWeight: FontWeight.w500,
                ),
              ),
              TextSpan(text: facts.substring(end)),
            ],
          ),
          TypeStyle.meta,
          color: palette.faint,
        ),
      ),
      link: Press(
        id: link.id,
        label: link.label,
        onTap: link.onTap,
        onPress: (isPressed) => setState(() => _isPressed = isPressed),
        corner: Corner.tag,
        builder: (_, _) => const SizedBox.expand(),
      ),
    );
  }
}

/// Puts `link` over some letters of `line`, as large as a finger needs.
class _LinkOver extends MultiChildRenderObjectWidget {
  _LinkOver({required this.letters, required this.room, required Widget line, required Widget link})
    : super(children: [line, link]);

  final TextSelection letters;
  final EdgeInsets room;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderLinkOver(letters, room);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderLinkOver).set(letters, room);
}

class _Spot extends ContainerBoxParentData<RenderBox> {}

class _RenderLinkOver extends RenderBox
    with ContainerRenderObjectMixin<RenderBox, _Spot>, RenderBoxContainerDefaultsMixin<RenderBox, _Spot> {
  _RenderLinkOver(this._letters, this._room);

  TextSelection _letters;
  EdgeInsets _room;

  void set(TextSelection letters, EdgeInsets room) {
    if (letters == _letters && room == _room) return;
    _letters = letters;
    _room = room;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _Spot) child.parentData = _Spot();
  }

  static RenderParagraph? _textIn(RenderObject box) {
    if (box is RenderParagraph) return box;
    RenderParagraph? found;
    box.visitChildren((child) => found ??= _textIn(child));
    return found;
  }

  @override
  void performLayout() {
    final line = firstChild!, link = lastChild!, width = constraints.maxWidth;
    line.layout(BoxConstraints(maxWidth: width), parentUsesSize: true);
    (line.parentData! as _Spot).offset = Offset(0, _room.top);
    size = constraints.constrain(Size(width, _room.top + line.size.height + _room.bottom));

    final boxes = _textIn(line)!.getBoxesForSelection(_letters).map((box) => box.toRect());
    final letters = (boxes.isEmpty ? Rect.zero : boxes.reduce((all, box) => all.expandToInclude(box))).shift(
      Offset(0, _room.top),
    );
    final wide = min(max(letters.width, Measure.hit), size.width), high = min(max(letters.height, Measure.hit), size.height);
    link.layout(BoxConstraints.tight(Size(wide, high)));
    (link.parentData! as _Spot).offset = Offset(
      (letters.center.dx - wide / 2).clamp(0, size.width - wide),
      (letters.center.dy - high / 2).clamp(0, size.height - high),
    );
  }

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) => defaultPaint(context, offset);
}
