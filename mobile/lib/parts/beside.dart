import 'dart:math';

import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';

import '../theme/metrics.dart';

/// `first` takes what `second` leaves of the line. When that's under `least`, `second` goes under it.
class Beside extends MultiChildRenderObjectWidget {
  Beside({super.key, required this.least, required Widget first, required Widget second})
    : super(children: [first, second]);

  final double least;

  @override
  RenderObject createRenderObject(BuildContext context) => _RenderBeside(least);

  @override
  void updateRenderObject(BuildContext context, RenderObject renderObject) =>
      (renderObject as _RenderBeside).least = least;
}

class _Spot extends ContainerBoxParentData<RenderBox> {}

class _RenderBeside extends RenderBox
    with ContainerRenderObjectMixin<RenderBox, _Spot>, RenderBoxContainerDefaultsMixin<RenderBox, _Spot> {
  _RenderBeside(this._least);

  static const _gap = Space.related;

  double _least;
  set least(double value) {
    if (value == _least) return;
    _least = value;
    markNeedsLayout();
  }

  @override
  void setupParentData(RenderBox child) {
    if (child.parentData is! _Spot) child.parentData = _Spot();
  }

  Size _place(ChildLayouter layout) {
    final width = constraints.maxWidth, first = firstChild!, second = lastChild!;
    void put(RenderBox child, Offset at) => (child.parentData! as _Spot).offset = at;

    final other = layout(second, BoxConstraints(maxWidth: width));
    final left = width - other.width - _gap;
    if (left < _least) {
      final field = layout(first, BoxConstraints.tightFor(width: width));
      put(first, Offset.zero);
      put(second, Offset(0, field.height + _gap));
      return Size(width, field.height + _gap + other.height);
    }
    final field = layout(first, BoxConstraints.tightFor(width: left)), height = max(field.height, other.height);
    put(first, Offset(0, (height - field.height) / 2));
    put(second, Offset(left + _gap, (height - other.height) / 2));
    return Size(width, height);
  }

  @override
  void performLayout() => size = constraints.constrain(_place(ChildLayoutHelper.layoutChild));

  @override
  bool hitTestChildren(BoxHitTestResult result, {required Offset position}) =>
      defaultHitTestChildren(result, position: position);

  @override
  void paint(PaintingContext context, Offset offset) => defaultPaint(context, offset);
}
