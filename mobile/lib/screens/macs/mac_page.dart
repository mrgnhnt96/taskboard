import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../alerts/alert.dart';
import '../../api/act.dart';
import '../../api/mac_error.dart';
import '../../connect/mac_link.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart' hide Way;
import '../../frame/page_frame.dart';
import '../../frame/reach_sheet.dart';
import '../../frame/times.dart';
import '../../macs/alert_choices.dart';
import '../../macs/mac_words.dart';
import '../../models/mac.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/each_minute.dart';
import '../../parts/fact_row.dart';
import '../../parts/notice.dart';
import '../../parts/option_row.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../work/two_columns.dart';
import 'face_page.dart';
import 'hours_section.dart';
import 'leave_sheet.dart';
import 'mac_head.dart';
import 'usage_meter.dart';

/// One Mac: how it's reached, its work hours, what's used of Claude, and what it tells this phone.
class MacPlace extends Place {
  const MacPlace(this.mac);

  @override
  final String mac;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _MacPage(mac, key: ValueKey(mac));
}

class _MacPage extends StatefulWidget {
  const _MacPage(this.mac, {super.key});

  final String mac;

  @override
  State<_MacPage> createState() => _MacPageState();
}

class _MacPageState extends State<_MacPage> {
  AlertChoices? _alerts;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final mac = Frame.of(context).macs[widget.mac];
    if (mac == null || identical(mac, _alerts?.mac)) return;
    _alerts?.dispose();
    _alerts = AlertChoices(mac);
  }

  @override
  void dispose() {
    _alerts?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final alerts = _alerts;
    if (alerts == null) {
      return const PageFrame(
        id: 'mac',
        title: 'Mac',
        leave: Leave.back,
        slivers: [SliverToBoxAdapter(child: QuietBlock('It isn’t connected any more'))],
      );
    }
    final mac = alerts.mac, about = mac.mac, isDown = mac.isGone;
    final hasFace = mac.record.nickname != null || mac.picture != null;
    void edit() => Frame.read(context).push(FacePlace(mac));
    final tone = !isDown
        ? Tone.plain
        : mac.isElsewhere
        ? Tone.idle
        : Tone.failed;
    return PageFrame(
      id: 'mac',
      title: mac.name,
      tone: tone,
      leave: Leave.back,
      trailing: BarPill(
        // Beside Back there's no room for more in large letters.
        hasFace || Room.of(context).isLargeText ? 'Edit' : 'Name this Mac',
        id: 'edit',
        label: hasFace ? 'Edit name and picture' : 'Name this Mac',
        picks: false,
        onTap: edit,
      ),
      head: MacHead(
        mac,
        state: isDown ? mac.how : null,
        tone: tone,
        about: isDown ? _lastHeard(mac) : about?.work,
        onPicture: edit,
      ),
      refresh: () async {
        mac.tryNow();
        if (!mac.isGone) await Future.wait([mac.look(), alerts.refresh()]);
      },
      slivers: [
        SliverToBoxAdapter(
          child: TwoColumns(
            first: [
              PageSection(id: 'connection', title: 'Connection', child: _Connection(mac)),
              if (about != null) HoursSection(mac, about),
            ],
            second: [
              if (about != null && about.usage.isNotEmpty) _UsageSection(about.usage),
              ListenableBuilder(listenable: alerts, builder: (context, _) => _AlertSection(alerts)),
            ],
          ),
        ),
        SliverToBoxAdapter(
          child: PageSection(
            child: Align(
              alignment: Alignment.centerLeft,
              child: LinkWords(
                'Disconnect ${mac.name}',
                id: 'disconnect',
                isFlush: true,
                color: Palette.of(context).failed.color,
                onTap: () => LeaveSheet.open(context, mac),
              ),
            ),
          ),
        ),
      ],
    );
  }

  static String? _lastHeard(MacStore mac) => switch (mac.record.heard) {
    final heard? => 'Last updated ${timeWords(heard, now: clock.now())}',
    null => null,
  };
}

class _Connection extends StatelessWidget {
  const _Connection(this.mac);

  final MacStore mac;

  @override
  Widget build(BuildContext context) {
    final isTrying = mac.state is Looking, isAway = mac.isThroughTailscale;
    final (line, link) = switch (Reading.of(mac).why) {
      WhyNot.noPermission => (
        'Off for Taskboard',
        LinkWords('Open Settings', id: 'open-settings', onTap: () => Phone.open(Phone.settings)),
      ),
      WhyNot.away => ('You’re on another network', null),
      WhyNot.notFound || WhyNot.noAnswer => (
        'No answer. It may be asleep or off.',
        LinkWords(isTrying ? 'Trying…' : 'Try again', id: 'try-again', onTap: isTrying ? null : mac.tryNow),
      ),
      null => switch (mac.wrong) {
        Lost(:final words, way: ConnectAgain(:final name)) => (
          words,
          LinkWords('Connect again', id: 'connect-again', onTap: () => Frame.read(context).connect(again: name)),
        ),
        Lost(:final words) => (words, null),
        null when isAway => ('You’re on another network', null),
        null => (mac.isConnected ? 'Connected' : 'Looking for it', null),
      },
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        FactRow('Same network', id: 'same-network', glyph: Glyph.wifi, lines: [line], link: link),
        if (mac.record.addresses.away == null)
          FactRow(
            'Other networks',
            id: 'other-networks',
            glyph: Glyph.away,
            lines: const ['Not set up'],
            link: LinkWords('Set up', id: 'set-up', onTap: () => ReachSheet.open(context, mac: mac)),
          )
        else
          FactRow(
            'Other networks',
            id: 'other-networks',
            glyph: Glyph.away,
            lines: [isAway ? 'Connected through Tailscale' : 'Ready, through Tailscale'],
          ),
      ],
    );
  }
}

class _UsageSection extends StatelessWidget {
  const _UsageSection(this.usage);

  final List<Usage> usage;

  @override
  Widget build(BuildContext context) => PageSection(
    id: 'usage',
    title: 'Claude usage',
    child: EachMinute(
      builder: (context, now) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.gutter,
        children: [for (final one in usage) UsageMeter(one, now: now)],
      ),
    ),
  );
}

class _AlertSection extends StatelessWidget {
  const _AlertSection(this.alerts);

  final AlertChoices alerts;

  @override
  Widget build(BuildContext context) {
    final mac = alerts.mac;
    // Never read, they aren't known to be on or off.
    if (!alerts.isKnown && mac.isGone) return const SizedBox.shrink();
    return Semantics(
      identifier: 'alerts',
      container: true,
      explicitChildNodes: true,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          PageSection(title: 'Alerts', child: _notices(context)),
          if (alerts.isKnown)
            for (final kind in AlertKind.values) _toggle(kind, isOn: alerts.isOn(kind)!)
          else if (!alerts.isUnreadable)
            const SkeletonRows(count: 3),
        ],
      ),
    );
  }

  Widget _toggle(AlertKind kind, {required bool isOn}) => OptionRow(
    glyph: kind.glyph,
    label: kind.title,
    id: 'alert-${kind.name}',
    isOn: isOn,
    onTap: alerts.mac.isGone ? null : () => alerts.set(kind, !isOn).ignore(),
  );

  Widget _notices(BuildContext context) {
    final notifications = Frame.of(context).notifications;
    return ListenableBuilder(
      listenable: notifications,
      builder: (context, _) => Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!alerts.isKnown && alerts.isUnreadable)
            Notice(
              'Its alerts can’t be read.',
              id: 'alerts-trouble',
              tone: Tone.failed,
              glyph: Glyph.stop,
              actions: [LinkWords('Try again', id: 'alerts-again', onTap: alerts.refresh)],
            ),
          ?switch (notifications.permission) {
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
              actions: [
                LinkWords('Turn on', id: 'turn-on', onTap: notifications.isAsking ? null : notifications.turnOn),
              ],
            ),
            _ => switch (alerts.trouble) {
              final why? => Notice(why, id: 'alerts-off', tone: Tone.idle, glyph: Glyph.phone),
              null => null,
            },
          },
          if (alerts.failed case (:final kind, :final isOn, :final why))
            Notice(
              why,
              id: 'failure',
              tone: Tone.failed,
              glyph: Glyph.stop,
              actions: [LinkWords('Try again', id: 'again', onTap: () => alerts.set(kind, isOn).ignore())],
            ),
        ],
      ),
    );
  }
}
