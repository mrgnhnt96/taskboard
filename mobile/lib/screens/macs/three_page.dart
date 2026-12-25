import 'package:flutter/widgets.dart';

import '../../alerts/alert.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/lost_banner.dart';
import '../../frame/page_frame.dart';
import '../../macs/alert_choices.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../work/two_columns.dart';
import 'alerts_section.dart';
import 'hours_section.dart';
import 'usage_section.dart';

/// Every Mac's work hours, what's used of Claude, and what it tells this phone.
class ThreePlace extends Place {
  const ThreePlace();

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => const _ThreePage();
}

class _ThreePage extends StatefulWidget {
  const _ThreePage();

  @override
  State<_ThreePage> createState() => _ThreePageState();
}

class _ThreePageState extends State<_ThreePage> {
  var _alerts = <AlertChoices>[];

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final macs = Frame.of(context).macs.all, before = _alerts;
    _alerts = [
      for (final mac in macs) before.where((alerts) => identical(alerts.mac, mac)).firstOrNull ?? AlertChoices(mac),
    ];
    for (final alerts in before) {
      if (!_alerts.contains(alerts)) alerts.dispose();
    }
  }

  @override
  void dispose() {
    for (final alerts in _alerts) {
      alerts.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), macs = frame.macs.all;
    return PageFrame(
      id: 'three',
      title: 'Hours, usage and alerts',
      leave: Leave.back,
      head: const PageHead(title: 'Hours, usage and alerts'),
      refresh: () async {
        frame.tryAgain([for (final mac in macs) mac.id]);
        await Future.wait([
          for (final alerts in _alerts)
            if (!alerts.mac.isGone) ...[alerts.mac.look(), alerts.refresh()],
        ]);
      },
      slivers: [
        SliverToBoxAdapter(
          child: TwoColumns(
            first: [const _Notifications(), LostBanner(macs), const HoursSection(), const UsageSection()],
            second: [AlertsSection(_alerts)],
          ),
        ),
      ],
    );
  }
}

/// That this phone shows none of the alerts, whatever is chosen under them.
class _Notifications extends StatelessWidget {
  const _Notifications();

  @override
  Widget build(BuildContext context) {
    final notifications = Frame.of(context).notifications;
    return ListenableBuilder(
      listenable: notifications,
      builder: (context, _) {
        final notice = switch (notifications.permission) {
          AlertPermission.refused => Notice(
            'Notifications are off for Taskboard.',
            id: 'notifications-off',
            tone: Tone.failed,
            glyph: Glyph.phone,
            actions: [
              LinkWords('Open Settings', id: 'notification-settings', onTap: () => Phone.open(Phone.notificationSettings)),
            ],
          ),
          AlertPermission.unasked => Notice(
            'Notifications aren’t on yet.',
            id: 'notifications-unasked',
            tone: Tone.idle,
            glyph: Glyph.phone,
            actions: [LinkWords('Turn on', id: 'turn-on', onTap: notifications.isAsking ? null : notifications.turnOn)],
          ),
          _ => null,
        };
        if (notice == null) return const SizedBox.shrink();
        return Padding(padding: Sides.of(context) + const EdgeInsets.only(top: Space.related), child: notice);
      },
    );
  }
}
