import 'package:flutter/widgets.dart';

import '../theme/motion.dart';

/// Comes in once, when it's first shown.
class Rising extends StatefulWidget {
  const Rising({super.key, required this.child});

  final Widget child;

  @override
  State<Rising> createState() => _RisingState();
}

class _RisingState extends State<Rising> with SingleTickerProviderStateMixin {
  late final _in = AnimationController(vsync: this, duration: Motion.move.duration)..forward().ignore();
  late final _curve = CurvedAnimation(parent: _in, curve: Motion.move.curve);

  @override
  void dispose() {
    _curve.dispose();
    _in.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Motion.rise(context, _curve, widget.child);
}
