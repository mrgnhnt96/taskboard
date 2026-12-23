import 'dart:async';

import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

/// Words that say how long ago something was are made again as each minute starts.
class EachMinute extends StatefulWidget {
  const EachMinute({super.key, required this.builder});

  final Widget Function(BuildContext context, DateTime now) builder;

  @override
  State<EachMinute> createState() => _EachMinuteState();
}

class _EachMinuteState extends State<EachMinute> {
  late Timer _next;

  @override
  void initState() {
    super.initState();
    _wait();
  }

  void _wait() {
    final now = clock.now();
    final left = const Duration(minutes: 1) - Duration(seconds: now.second, milliseconds: now.millisecond);
    _next = Timer(left, () => setState(_wait));
  }

  @override
  void dispose() {
    _next.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => widget.builder(context, clock.now());
}
