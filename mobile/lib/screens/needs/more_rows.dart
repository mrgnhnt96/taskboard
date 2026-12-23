
import 'package:flutter/widgets.dart';

/// The end of a list that has more. Coming on the screen reads the next rows.
class MoreRows extends StatefulWidget {
  const MoreRows(this.more, {super.key, required this.child});

  final Future<bool> Function() more;
  final Widget child;

  @override
  State<MoreRows> createState() => _MoreRowsState();
}

class _MoreRowsState extends State<MoreRows> {
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) widget.more().ignore();
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
