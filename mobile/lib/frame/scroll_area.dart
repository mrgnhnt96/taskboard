import 'package:flutter/widgets.dart';

/// A page's scroll area by its name, which turns a page up or down when it's asked to. The scroll
/// view's own node takes that too, but it moves in the tree once the bar over it is pinned, and
/// the name would stay behind on a node that can't scroll.
class ScrollArea extends StatefulWidget {
  const ScrollArea({required this.id, required this.controller, required this.child, super.key});

  final String id;
  final ScrollController controller;
  final Widget child;

  @override
  State<ScrollArea> createState() => _ScrollAreaState();
}

class _ScrollAreaState extends State<ScrollArea> {
  var _hasAbove = false;
  var _hasBelow = false;

  bool _moved(ScrollMetrics now) {
    if (now.axis != Axis.vertical) return false;
    final hasAbove = now.extentBefore > 0, hasBelow = now.extentAfter > 0;
    if (hasAbove != _hasAbove || hasBelow != _hasBelow) {
      setState(() {
        _hasAbove = hasAbove;
        _hasBelow = hasBelow;
      });
    }
    return false;
  }

  void _turn(int pages) {
    final position = widget.controller.position;
    final to = position.pixels + pages * position.viewportDimension * 0.8;
    position.moveTo(to, duration: const Duration(milliseconds: 300), curve: Curves.ease);
  }

  @override
  Widget build(BuildContext context) => NotificationListener<ScrollMetricsNotification>(
    onNotification: (now) => now.depth == 0 && _moved(now.metrics),
    child: NotificationListener<ScrollUpdateNotification>(
      onNotification: (now) => now.depth == 0 && _moved(now.metrics),
      child: Semantics(
        identifier: widget.id,
        container: true,
        explicitChildNodes: true,
        // Named for the way a finger moves.
        onScrollUp: _hasBelow ? () => _turn(1) : null,
        onScrollDown: _hasAbove ? () => _turn(-1) : null,
        child: widget.child,
      ),
    ),
  );
}
