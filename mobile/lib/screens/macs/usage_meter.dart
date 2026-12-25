import 'package:flutter/widgets.dart';

import '../../macs/mac_words.dart';
import '../../models/mac.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// How much of one of Claude's limits is used, and when it starts again.
class UsageMeter extends StatelessWidget {
  const UsageMeter(this.usage, {super.key, required this.now, this.isShort = false});

  final Usage usage;
  final DateTime now;

  /// It's beside another.
  final bool isShort;

  static const _height = 8.0;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isHot = usage.isHot, corner = BorderRadius.circular(_height / 2);
    return MergeSemantics(
      child: Semantics(
        identifier: 'usage-${usage.key.replaceAll('_', '-')}',
        container: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Wrap(
              alignment: WrapAlignment.spaceBetween,
              spacing: isShort ? Space.related : Space.item,
              children: [
                Words(usage.title, TypeStyle.body, color: palette.prose),
                Words('${usage.pct.toInt()}% used', TypeStyle.strong, color: isHot ? palette.failed.color : palette.text),
              ],
            ),
            Container(
              height: _height,
              margin: const EdgeInsets.only(top: Space.related, bottom: Space.inside),
              decoration: BoxDecoration(color: palette.divider, borderRadius: corner),
              foregroundDecoration: BoxDecoration(border: Border.all(color: palette.outline), borderRadius: corner),
              clipBehavior: Clip.antiAlias,
              child: FractionallySizedBox(
                alignment: Alignment.centerLeft,
                widthFactor: (usage.pct / 100).clamp(0, 1),
                child: ColoredBox(color: palette.shades(isHot ? Tone.failed : Tone.working).color),
              ),
            ),
            if (usage.resets(now: now, isShort: isShort) case final resets?) Words(resets, TypeStyle.meta, color: palette.faint),
          ],
        ),
      ),
    );
  }
}
