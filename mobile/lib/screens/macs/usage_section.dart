import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../macs/mac_words.dart';
import '../../parts/each_minute.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'mac_pic.dart';
import 'usage_meter.dart';

/// What each Mac has used of Claude's limits. Those that don't say are left out.
class UsageSection extends StatelessWidget {
  const UsageSection({super.key});

  @override
  Widget build(BuildContext context) {
    final macs = Frame.of(context).macs, isOne = macs.all.length == 1;
    final shown = [
      for (final mac in macs.all)
        if (mac.isUnseen || (mac.mac?.usage.isNotEmpty ?? false)) mac,
    ];
    if (shown.isEmpty) return const SizedBox.shrink();
    return PageSection(
      id: 'three.usage',
      title: 'Claude usage',
      titleId: 'three.usage.title',
      child: Semantics(
        identifier: 'three.usage.mac',
        container: true,
        explicitChildNodes: true,
        child: EachMinute(
          builder: (context, now) => Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: Space.group,
            children: [
              for (final mac in shown)
                Semantics(
                  identifier: 'mac-${mac.id}',
                  container: true,
                  explicitChildNodes: true,
                  child: isOne ? _meters(context, mac, now, isShort: false) : _row(context, mac, macs.fullName(mac), now),
                ),
            ],
          ),
        ),
      ),
    );
  }

  static Widget _row(BuildContext context, MacStore mac, String name, DateTime now) => Semantics(
    identifier: 'three.usage.mac.row',
    container: true,
    explicitChildNodes: true,
    child: Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: Space.item,
      children: [
        MacPic.of(context, mac),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: Space.item,
            children: [
              Container(
                constraints: const BoxConstraints(minHeight: 40),
                alignment: Alignment.centerLeft,
                child: Semantics(
                  header: true,
                  child: Words(name, TypeStyle.strong, color: Palette.of(context).text),
                ),
              ),
              _meters(context, mac, now, isShort: true),
            ],
          ),
        ),
      ],
    ),
  );

  static Widget _meters(BuildContext context, MacStore mac, DateTime now, {required bool isShort}) {
    final usage = mac.mac?.usage;
    if (usage == null) return const SkeletonLines([1, .6]);
    final meters = [for (final one in usage) UsageMeter(one, now: now, isShort: isShort)];
    if (!isShort || Room.of(context).isLargeText) {
      return Column(crossAxisAlignment: CrossAxisAlignment.stretch, spacing: Space.gutter, children: meters);
    }
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: Space.gutter,
      children: [for (final meter in meters) Expanded(child: meter)],
    );
  }
}
