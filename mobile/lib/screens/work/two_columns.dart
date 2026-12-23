import 'package:flutter/widgets.dart';

import '../../parts/rows.dart';
import '../../theme/metrics.dart';

/// Beside each other where there's room for both.
class TwoColumns extends StatelessWidget {
  const TwoColumns({super.key, required this.first, required this.second});

  final List<Widget> first;
  final List<Widget> second;

  @override
  Widget build(BuildContext context) {
    Widget column(List<Widget> all) => Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: all);
    final isWide = MediaQuery.sizeOf(context).width >= 640 && !Room.of(context).isLargeText;
    if (!isWide || first.isEmpty || second.isEmpty) return column([...first, ...second]);
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Sides.column(context, isFirst: true, child: column(first)),
        Sides.column(context, isFirst: false, child: column(second)),
      ],
    );
  }
}
