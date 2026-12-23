import 'package:flutter/widgets.dart';

import '../../theme/motion.dart';

/// A row that opens when it comes and closes when it goes. Over the top edge it does so at once, and what's on the
/// screen stays where it is.
class LiveRow extends StatefulWidget {
  const LiveRow({
    super.key,
    required this.isNew,
    required this.isLeaving,
    required this.scroll,
    required this.lid,
    required this.child,
  });

  final bool isNew;
  final bool isLeaving;
  final ScrollController scroll;

  /// Where what's on the screen starts, under the bars.
  final double Function() lid;
  final Widget child;

  @override
  State<LiveRow> createState() => _LiveRowState();
}

class _LiveRowState extends State<LiveRow> with SingleTickerProviderStateMixin {
  final _row = GlobalKey();
  late final _open = AnimationController(vsync: this, duration: Motion.move.duration, value: widget.isNew ? 0 : 1);
  late final _curve = CurvedAnimation(parent: _open, curve: Motion.move.curve);

  @override
  void initState() {
    super.initState();
    if (widget.isNew) WidgetsBinding.instance.addPostFrameCallback((_) => _move(isOpen: true));
  }

  @override
  void didUpdateWidget(LiveRow old) {
    super.didUpdateWidget(old);
    if (widget.isLeaving != old.isLeaving) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _move(isOpen: !widget.isLeaving));
    }
  }

  @override
  void dispose() {
    _curve.dispose();
    _open.dispose();
    super.dispose();
  }

  void _move({required bool isOpen}) {
    if (!mounted) return;
    final to = isOpen ? 1.0 : 0.0;
    final box = context.findRenderObject() as RenderBox?, row = _row.currentContext?.findRenderObject() as RenderBox?;
    if (box == null || row == null || !box.attached || !widget.scroll.hasClients) {
      _open.value = to;
      return;
    }
    // The row that's there has its height, and one that isn't is closed: its bottom is its top.
    final isOver = box.localToGlobal(Offset(0, box.size.height)).dy <= widget.lid() + .5;
    if (isOver) {
      final change = row.size.height * (to - _open.value);
      widget.scroll.position.correctBy(change);
      _open.value = to;
      return;
    }
    _open.animateTo(to).ignore();
  }

  @override
  Widget build(BuildContext context) {
    final isStill = Motion.isStill(context);
    return AnimatedBuilder(
      animation: _curve,
      builder: (context, child) => _open.value == 1
          ? child!
          : ClipRect(
              child: Align(
                alignment: Alignment.topLeft,
                heightFactor: isStill ? (_open.value == 0 ? 0 : 1) : _curve.value,
                child: Opacity(opacity: _curve.value, child: child),
              ),
            ),
      child: KeyedSubtree(key: _row, child: widget.child),
    );
  }
}
