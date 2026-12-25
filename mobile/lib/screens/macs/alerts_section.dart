import 'package:flutter/widgets.dart';

import '../../alerts/alert.dart';
import '../../api/act.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../macs/alert_choices.dart';
import '../../macs/mac_words.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/option_row.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import 'mac_pic.dart';

/// What each Mac tells this phone. A single one's switches are on the page, and others' in a sheet each.
class AlertsSection extends StatelessWidget {
  const AlertsSection(this.all, {super.key});

  final List<AlertChoices> all;

  @override
  Widget build(BuildContext context) {
    final only = all.length == 1 ? all.single : null;
    return ListenableBuilder(
      listenable: Listenable.merge(all),
      builder: (context, _) {
        // Never read, they aren't known to be on or off.
        if (only != null && !only.isKnown && only.mac.isGone) return const SizedBox.shrink();
        return Semantics(
          identifier: 'three.alerts',
          container: true,
          explicitChildNodes: true,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              PageSection(
                title: 'Alerts',
                titleId: 'three.alerts.title',
                child: only == null ? const SizedBox.shrink() : _AlertNotices(only),
              ),
              if (only != null)
                _Switches(only)
              else
                Semantics(
                  identifier: 'three.alerts.mac',
                  container: true,
                  explicitChildNodes: true,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      for (final alerts in all)
                        Semantics(
                          identifier: 'mac-${alerts.mac.id}',
                          container: true,
                          explicitChildNodes: true,
                          child: _row(context, alerts),
                        ),
                    ],
                  ),
                ),
            ],
          ),
        );
      },
    );
  }

  static Widget _row(BuildContext context, AlertChoices alerts) {
    final mac = alerts.mac, isUnread = !alerts.isKnown && alerts.isUnreadable && !mac.isGone;
    final canOpen = alerts.isKnown || isUnread;
    return Choice(
      Frame.of(context).macs.fullName(mac),
      id: 'three.alerts.mac.row',
      picture: MacPic.of(context, mac),
      about: isUnread
          ? null
          : alerts.isKnown
          ? _count(alerts)
          : mac.isGone
          ? mac.doing
          : 'Looking for it',
      trouble: isUnread ? 'Can’t be read' : null,
      leads: canOpen,
      onTap: canOpen ? () => openSheet<void>(context, (_) => _AlertsSheet(alerts)).ignore() : null,
    );
  }

  static String _count(AlertChoices alerts) {
    const kinds = AlertKind.values;
    return switch (kinds.where((kind) => alerts.isOn(kind)!).length) {
      0 => 'All off',
      final on when on == kinds.length => 'All on',
      final on => '$on of ${kinds.length} on',
    };
  }
}

class _AlertsSheet extends StatelessWidget {
  const _AlertsSheet(this.alerts);

  final AlertChoices alerts;

  @override
  Widget build(BuildContext context) {
    final macs = Frame.of(context).macs;
    return ListenableBuilder(
      listenable: alerts,
      builder: (context, _) => SheetFrame(
        'Alerts from ${macs.fullName(alerts.mac)}',
        id: 'alerts',
        children: [
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
            child: _AlertNotices(alerts, saysGone: true),
          ),
          _Switches(alerts),
        ],
      ),
    );
  }
}

class _Switches extends StatelessWidget {
  const _Switches(this.alerts);

  final AlertChoices alerts;

  @override
  Widget build(BuildContext context) {
    // One that was just disconnected takes no more changes.
    final isOff = alerts.mac.isGone || !Frame.of(context).macs.all.contains(alerts.mac);
    if (!alerts.isKnown) return alerts.isUnreadable ? const SizedBox.shrink() : const SkeletonRows(count: 3);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final kind in AlertKind.values)
          OptionRow(
            glyph: kind.glyph,
            label: kind.title,
            id: 'alert-${kind.name}',
            isOn: alerts.isOn(kind)!,
            onTap: isOff ? null : () => alerts.set(kind, !alerts.isOn(kind)!).ignore(),
          ),
      ],
    );
  }
}

/// Why a Mac's alerts can't be read, sent or changed.
class _AlertNotices extends StatelessWidget {
  const _AlertNotices(this.alerts, {this.saysGone = false});

  final AlertChoices alerts;

  /// The page behind says it otherwise.
  final bool saysGone;

  @override
  Widget build(BuildContext context) {
    final notifications = Frame.of(context).notifications, mac = alerts.mac;
    return ListenableBuilder(
      listenable: notifications,
      builder: (context, _) {
        final isAllowed = switch (notifications.permission) {
          AlertPermission.refused || AlertPermission.unasked => false,
          _ => true,
        };
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            if (saysGone && mac.isGone)
              Notice(
                'Can’t reach it, so these can’t change now.',
                id: 'alerts-gone',
                tone: mac.isElsewhere ? Tone.idle : Tone.failed,
              ),
            if (!alerts.isKnown && alerts.isUnreadable)
              Notice(
                'Its alerts can’t be read.',
                id: 'alerts-trouble',
                tone: Tone.failed,
                glyph: Glyph.stop,
                actions: [LinkWords('Try again', id: 'alerts-again', onTap: alerts.refresh)],
              ),
            // The page says first that this iPhone doesn't allow any.
            if (alerts.trouble case final why? when isAllowed)
              Notice(why, id: 'alerts-off', tone: Tone.idle, glyph: Glyph.phone),
            if (alerts.failed case (:final kind, :final isOn, :final why))
              Notice(
                why,
                id: 'failure',
                tone: Tone.failed,
                glyph: Glyph.stop,
                actions: [LinkWords('Try again', id: 'again', onTap: () => alerts.set(kind, isOn).ignore())],
              ),
          ],
        );
      },
    );
  }
}
