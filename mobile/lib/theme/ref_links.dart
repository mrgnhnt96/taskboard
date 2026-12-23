import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import 'metrics.dart';
import 'palette.dart';

/// Makes the numbers of tasks, goals and backlog items in the [Words] under it links, as `T12` and `G3` are, and its
/// [WebSpan]s.
class RefLinks extends InheritedWidget {
  const RefLinks({super.key, required this.open, this.own, required super.child});

  /// For what does something of its own when it's pressed.
  const RefLinks.none({super.key, required super.child}) : open = null, own = null;

  /// Gets the number, or the address of a web page.
  final ValueChanged<String>? open;

  /// What the page is about, which has nowhere to go.
  final String? own;

  static RefLinks? maybeOf(BuildContext context) => context.dependOnInheritedWidgetOfExactType<RefLinks>();

  /// Where the links in `span` are, in their order.
  List<LinkPlace> placesIn(InlineSpan span) {
    if (open == null) return const [];
    final webs = <LinkPlace>[];
    var at = 0;
    span.visitChildren((piece) {
      final words = piece is TextSpan ? piece.text ?? '' : '\uFFFC', end = at + words.length;
      if (piece is WebSpan) {
        // The words of one link can be in more than one style.
        final isSame = webs.isNotEmpty && webs.last.end == at && webs.last.opens == piece.url;
        final before = isSame ? webs.removeLast() : (start: at, end: at, opens: piece.url, says: '');
        webs.add((start: before.start, end: end, opens: piece.url, says: before.says + words));
      }
      at = end;
      return true;
    });
    final text = span.toPlainText(includeSemanticsLabels: false);
    return [
      ...webs,
      for (final match in _ref.allMatches(text))
        if (match[0] != own && !webs.any((web) => match.start < web.end && match.end > web.start))
          (start: match.start, end: match.end, opens: match[0]!, says: match[0]!),
    ]..sort((a, b) => a.start - b.start);
  }

  // Not in the middle of a branch or a version: `fix-T12`, `T4-beta`, `B2.1`. `T4-T6` is two.
  static final _ref = RegExp(r'(?<![A-Za-z0-9_]|[A-Za-z]-)[TGHB][1-9]\d*(?![A-Za-z0-9_]|-[a-z]|\.\d)');

  @override
  bool updateShouldNotify(RefLinks old) => own != old.own || (open == null) != (old.open == null);
}

/// A link in a text: what it opens, and its words.
typedef LinkPlace = ({int start, int end, String opens, String says});

/// Words that open a web page.
class WebSpan extends TextSpan {
  const WebSpan(this.url, {super.text, super.style});

  final String url;

  @override
  bool operator ==(Object other) => super == other && other is WebSpan && other.url == url;

  @override
  int get hashCode => Object.hash(super.hashCode, url);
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
  LinkPlace? _pressed;

  /// Found once for a text, not for each touch.
  late var _places = widget.links.placesIn(widget.span);

  @override
  void didUpdateWidget(LinkedText old) {
    super.didUpdateWidget(old);
    _places = widget.links.placesIn(widget.span);
  }

  void _press(LinkPlace? place) {
    if (mounted && place != _pressed) setState(() => _pressed = place);
  }

  /// The link nearest to a finger, which needs more room than the letters have.
  LinkPlace? _at(Offset finger) {
    RenderObject? found = _text.currentContext?.findRenderObject();
    while (found != null && found is! RenderParagraph) {
      RenderObject? inner;
      found.visitChildren((child) => inner ??= child);
      found = inner;
    }
    if (found is! RenderParagraph) return null;
    LinkPlace? nearest;
    var least = double.infinity;
    for (final place in _places) {
      final letters = TextSelection(baseOffset: place.start, extentOffset: place.end);
      for (final box in found.getBoxesForSelection(letters)) {
        final rect = box.toRect();
        final room = Rect.fromCenter(
          center: rect.center,
          width: rect.width < Measure.hit ? Measure.hit : rect.width,
          height: rect.height < Measure.hit ? Measure.hit : rect.height,
        );
        // From its edge: the middle of a long link can be further than another link beside it.
        final edge = Offset(finger.dx.clamp(rect.left, rect.right), finger.dy.clamp(rect.top, rect.bottom));
        final far = (edge - finger).distanceSquared;
        if (room.contains(finger) && far < least) {
          least = far;
          nearest = place;
        }
      }
    }
    return nearest;
  }

  InlineSpan _coloured(Color color) {
    var at = 0;
    InlineSpan colour(InlineSpan span) {
      if (span is! TextSpan) {
        at++;
        return span;
      }
      final text = span.text ?? '', start = at, end = at + text.length, pieces = <InlineSpan>[];
      for (final place in _places) {
        if (place.end <= at || place.start >= end) continue;
        if (place.start > at) pieces.add(TextSpan(text: text.substring(at - start, place.start - start)));
        final from = place.start > at ? place.start : at;
        at = place.end < end ? place.end : end;
        pieces.add(
          TextSpan(
            text: text.substring(from - start, at - start),
            style: TextStyle(
              color: place == _pressed ? color.withValues(alpha: .6) : color,
              fontWeight: span.style?.fontWeight ?? FontWeight.w500,
            ),
          ),
        );
      }
      if (at < end) pieces.add(TextSpan(text: text.substring(at - start)));
      at = end;
      return TextSpan(
        style: span.style,
        children: [...pieces, for (final child in span.children ?? const <InlineSpan>[]) colour(child)],
      );
    }

    return colour(widget.span);
  }

  @override
  Widget build(BuildContext context) {
    final open = widget.links.open!;
    final links = {for (final place in _places) place.opens: place.says};
    return Semantics(
      label: widget.span.toPlainText(includePlaceholders: false),
      onTap: links.length == 1 ? () => open(links.keys.single) : null,
      onTapHint: links.length == 1 ? 'open ${links.values.single}' : null,
      customSemanticsActions: {
        for (final MapEntry(key: opens, value: says) in links.entries)
          CustomSemanticsAction(label: 'Open $says'): () => open(opens),
      },
      child: ExcludeSemantics(
        child: GestureDetector(
          onTapDown: (tap) => _press(_at(tap.localPosition)),
          onTapCancel: () => _press(null),
          onTapUp: (tap) {
            final place = _pressed ?? _at(tap.localPosition);
            _press(null);
            if (place != null) open(place.opens);
          },
          child: _OnlyLinks(
            isLink: (finger) => _at(finger) != null,
            child: KeyedSubtree(key: _text, child: widget.builder(_coloured(Palette.of(context).link))),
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
