import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'metrics.dart';
import 'palette.dart';

/// Makes the numbers of tasks, goals and backlog items in the [Words] under it links, as `T12` and `G3` are.
class RefLinks extends InheritedWidget {
  const RefLinks({super.key, required this.open, this.own, required super.child});

  /// For what does something of its own when it's pressed.
  const RefLinks.none({super.key, required super.child}) : open = null, own = null;

  final ValueChanged<String>? open;

  /// What the page is about, which has nowhere to go.
  final String? own;

  static RefLinks? maybeOf(BuildContext context) => context.dependOnInheritedWidgetOfExactType<RefLinks>();

  /// Where the links in `text` are.
  List<({int start, String ref})> placesIn(String text) => [
    if (open != null)
      for (final match in _ref.allMatches(text))
        if (match[0] != own) (start: match.start, ref: match[0]!),
  ];

  // Not in the middle of a branch or a version: `fix-T12`, `T4-beta`, `B2.1`. `T4-T6` is two.
  static final _ref = RegExp(r'(?<![A-Za-z0-9_]|[A-Za-z]-)[TGHB][1-9]\d*(?![A-Za-z0-9_]|-[a-z]|\.\d)');

  @override
  bool updateShouldNotify(RefLinks old) => own != old.own || (open == null) != (old.open == null);
}

/// Text with links in it. VoiceOver reads it as one, and has an action for each link.
class LinkedText extends StatefulWidget {
  const LinkedText(this.span, {super.key, required this.links, required this.builder});

  final InlineSpan span;
  final RefLinks links;

  /// Shows the text, with its links in their colour.
  final Widget Function(InlineSpan span) builder;

  @override
  State<LinkedText> createState() => _LinkedTextState();
}

class _LinkedTextState extends State<LinkedText> {
  final _text = GlobalKey();
  String? _pressed;

  void _press(String? ref) {
    if (mounted && ref != _pressed) setState(() => _pressed = ref);
  }

  String get _plain => widget.span.toPlainText(includeSemanticsLabels: false);

  /// The link nearest to a finger, which needs more room than the letters have.
  String? _at(Offset finger) {
    RenderObject? found = _text.currentContext?.findRenderObject();
    while (found != null && found is! RenderParagraph) {
      RenderObject? inner;
      found.visitChildren((child) => inner ??= child);
      found = inner;
    }
    if (found is! RenderParagraph) return null;
    String? nearest;
    var least = double.infinity;
    for (final (:start, :ref) in widget.links.placesIn(_plain)) {
      final letters = TextSelection(baseOffset: start, extentOffset: start + ref.length);
      for (final box in found.getBoxesForSelection(letters)) {
        final rect = box.toRect();
        final room = Rect.fromCenter(
          center: rect.center,
          width: rect.width < Measure.hit ? Measure.hit : rect.width,
          height: rect.height < Measure.hit ? Measure.hit : rect.height,
        );
        final far = (rect.center - finger).distanceSquared;
        if (room.contains(finger) && far < least) {
          least = far;
          nearest = ref;
        }
      }
    }
    return nearest;
  }

  InlineSpan _coloured(InlineSpan span, Color color) {
    if (span is! TextSpan) return span;
    final text = span.text ?? '', pieces = <InlineSpan>[];
    var from = 0;
    for (final (:start, :ref) in widget.links.placesIn(text)) {
      if (start > from) pieces.add(TextSpan(text: text.substring(from, start)));
      pieces.add(
        TextSpan(
          text: ref,
          style: TextStyle(color: ref == _pressed ? color.withValues(alpha: .6) : color, fontWeight: FontWeight.w500),
        ),
      );
      from = start + ref.length;
    }
    if (from < text.length) pieces.add(TextSpan(text: text.substring(from)));
    return TextSpan(
      style: span.style,
      children: [...pieces, for (final child in span.children ?? const <InlineSpan>[]) _coloured(child, color)],
    );
  }

  @override
  Widget build(BuildContext context) {
    final open = widget.links.open!;
    final refs = {for (final place in widget.links.placesIn(_plain)) place.ref};
    return Semantics(
      label: widget.span.toPlainText(includePlaceholders: false),
      onTap: refs.length == 1 ? () => open(refs.single) : null,
      onTapHint: refs.length == 1 ? 'open ${refs.single}' : null,
      customSemanticsActions: {
        for (final ref in refs) CustomSemanticsAction(label: 'Open $ref'): () => open(ref),
      },
      child: ExcludeSemantics(
        child: GestureDetector(
          onTapDown: (tap) => _press(_at(tap.localPosition)),
          onTapCancel: () => _press(null),
          onTapUp: (tap) {
            final ref = _pressed ?? _at(tap.localPosition);
            _press(null);
            if (ref != null) open(ref);
          },
          child: _OnlyLinks(
            isLink: (finger) => _at(finger) != null,
            child: KeyedSubtree(key: _text, child: widget.builder(_coloured(widget.span, Palette.of(context).link))),
          ),
        ),
      ),
    );
  }
}

/// Lets a finger through that isn't on a link, to whatever is around the text.
class _OnlyLinks extends SingleChildRenderObjectWidget {
  const _OnlyLinks({required this.isLink, required super.child});

  final bool Function(Offset finger) isLink;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderOnlyLinks(isLink);

  @override
  void updateRenderObject(BuildContext context, _RenderOnlyLinks box) => box.isLink = isLink;
}

class _RenderOnlyLinks extends RenderProxyBox {
  _RenderOnlyLinks(this.isLink);

  bool Function(Offset finger) isLink;

  @override
  bool hitTest(BoxHitTestResult result, {required Offset position}) =>
      size.contains(position) && isLink(position) && super.hitTest(result, position: position);
}
