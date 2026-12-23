import 'package:flutter/widgets.dart';

import '../alerts/alert.dart';
import '../alerts/notifications.dart';
import '../frame/frame.dart';
import '../frame/page_frame.dart';
import '../native/phone.dart';
import '../parts/buttons.dart';
import '../parts/goal_thread.dart';
import '../parts/rows.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'connect_flow.dart';
import 'scan_box.dart';

/// Connects a Mac, one step at a time, over everything else.
class ConnectPage extends StatefulWidget {
  const ConnectPage(this.flow, {super.key});

  final ConnectFlow flow;

  @override
  State<ConnectPage> createState() => _ConnectPageState();
}

class _ConnectPageState extends State<ConnectPage> {
  late var _step = widget.flow.step;
  late var _problem = widget.flow.scanProblem;
  Notifications? _alerts;

  @override
  void initState() {
    super.initState();
    widget.flow.addListener(_moved);
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _alerts ??= Frame.of(context).notifications..addListener(_alertsChanged);
  }

  void _alertsChanged() => setState(() {});

  @override
  void dispose() {
    widget.flow.removeListener(_moved);
    _alerts?.removeListener(_alertsChanged);
    super.dispose();
  }

  void _moved() {
    final step = widget.flow.step, problem = widget.flow.scanProblem;
    if (step.runtimeType != _step.runtimeType) feel(step);
    if (problem != null && problem != _problem) feel(Failed(problem, '', const []));
    setState(() {
      _step = step;
      _problem = problem;
    });
  }

  /// The first Mac is when alerts start to mean something.
  bool get _offersAlerts {
    final alerts = _alerts!;
    return !widget.flow.isAnother && (alerts.isAsking || alerts.permission == AlertPermission.unasked);
  }

  Future<void> _turnOnAlerts() async {
    final frame = Frame.read(context);
    await frame.notifications.turnOn();
    // Whatever they chose, there's nothing left to do here.
    if (mounted) frame.endConnecting();
  }

  @override
  Widget build(BuildContext context) {
    final flow = widget.flow, step = _step, alerts = Frame.of(context).notifications, says = _says(step);
    return PageFrame(
      id: 'connect',
      title: says.title,
      tone: says.tone,
      leave: step is! Done && (flow.isAnother || step is! ToStart) ? Leave.cancel : null,
      onLeave: flow.isAnother ? Frame.read(context).endConnecting : flow.cancel,
      hasSearch: false,
      hasUndos: false,
      head: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (!Room.of(context).isShort) _Between(says.thread, tone: says.tone),
          PageHead(title: says.title, prose: says.text.isEmpty ? null : says.text, tone: says.tone, isLive: true),
        ],
      ),
      actions: [
        ...switch (step) {
          ToStart() => [Pill('Scan the code', id: 'scan', look: PillLook.main, onTap: flow.scan)],
          ToScan() => const [],
          Finding() || Confirming() => [Pill('Scan again', id: 'scan', onTap: flow.scan)],
          Done() when _offersAlerts => [
            Pill('Not now', id: 'alerts-not-now', onTap: alerts.isAsking ? null : Frame.read(context).endConnecting),
            Pill(
              'Turn on alerts',
              id: 'alerts-on',
              look: PillLook.main,
              onTap: alerts.isAsking ? null : _turnOnAlerts,
            ),
          ],
          Done() => [Pill('Done', id: 'connected', look: PillLook.main, onTap: Frame.read(context).endConnecting)],
          Failed(:final ways) => [
            for (final way in ways.reversed) _way(way, look: way == ways.first ? PillLook.main : PillLook.quiet),
          ],
        },
      ],
      slivers: [
        SliverToBoxAdapter(
          child: Builder(
            builder: (context) => Padding(
              padding: Sides.of(context) + EdgeInsets.only(top: step is Done ? Space.group : Space.gutter),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: Space.gutter,
                children: _body(step),
              ),
            ),
          ),
        ),
      ],
    );
  }

  Pill _way(ConnectWay way, {required PillLook look}) => switch (way) {
    ConnectWay.scan => Pill('Scan again', id: 'scan', look: look, onTap: widget.flow.scan),
    ConnectWay.again => Pill('Try again', id: 'try-again', look: look, onTap: widget.flow.again),
    ConnectWay.settings => Pill(
      'Open Settings',
      id: 'open-settings',
      look: look,
      onTap: () => Phone.open(Phone.settings),
    ),
  };

  List<Widget> _body(ConnectStep step) => switch (step) {
    ToStart() => const [
      Column(
        children: [
          NeededRow('Same network as the Mac', glyph: Glyph.wifi, how: 'Usually your home or office Wi-Fi.'),
          NeededRow('Taskboard open on the Mac', glyph: Glyph.mac, how: 'Settings, then Phones, shows the code.'),
        ],
      ),
    ],
    ToScan() => [ScanBox(widget.flow)],
    Confirming(:final check) => [
      Semantics(
        identifier: 'check',
        label: 'Both screens show ${check.split('').join(' ')}',
        container: true,
        excludeSemantics: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Words('Both screens show', TypeStyle.meta, color: Palette.of(context).faint),
            Words(
              '${check.substring(0, 3)} ${check.substring(3)}',
              TypeStyle.headline,
              color: Palette.of(context).text,
              isTabular: true,
            ),
          ],
        ),
      ),
    ],
    Done() when _offersAlerts => [
      Semantics(
        identifier: 'alerts',
        container: true,
        explicitChildNodes: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: Space.related,
          children: [
            Semantics(
              header: true,
              child: Words('Hear when an agent is stuck', TypeStyle.bold, color: Palette.of(context).text),
            ),
            Words(
              'An alert comes when a question, a failure or a finished goal needs you. On the Mac’s network, short '
              'questions can be answered from the lock screen.',
              TypeStyle.body,
              color: Palette.of(context).prose,
            ),
          ],
        ),
      ),
    ],
    Finding() || Done() || Failed() => const [],
  };

  ({String title, String text, Tone tone, List<Segment> thread}) _says(ConnectStep step) {
    return switch (step) {
      ToStart() => (
        title: switch (widget.flow.lapsed) {
          final name? => 'Connect $name again',
          null => widget.flow.isAnother ? 'Connect another Mac' : 'Connect your Mac',
        },
        text: widget.flow.lapsed != null
            ? 'It no longer knows this iPhone. Scanning its code connects the two again.'
            : widget.flow.isAnother
            ? 'Its goals and questions join the ones already here.'
            : 'Your agents keep working there. This iPhone shows what they need and sends your answers.',
        tone: Tone.working,
        thread: const [.waiting, .waiting, .waiting, .waiting],
      ),
      ToScan() => (
        title: 'Point at the code',
        text: 'On the Mac, open Taskboard, then Settings, then Phones.',
        tone: Tone.working,
        thread: const [.running, .waiting, .waiting, .waiting],
      ),
      Finding(:final mac) => (
        title: 'Finding $mac',
        text: 'If iOS asks, allow Taskboard to use your local network.',
        tone: Tone.working,
        thread: const [.done, .running, .waiting, .waiting],
      ),
      Confirming(:final mac) => (
        title: 'Confirm on $mac',
        text: 'It is asking whether to let “${widget.flow.phoneName}” in.',
        tone: Tone.needs,
        thread: const [.done, .done, .current, .waiting],
      ),
      Done(:final mac, :final needs) => (
        title: '$mac is connected',
        text: switch (needs) {
          0 => 'Nothing there needs you.',
          1 => '1 thing there needs you.',
          _ => '$needs things there need you.',
        },
        tone: Tone.done,
        thread: const [.done, .done, .done, .done],
      ),
      Failed(:final title, :final text) => (
        title: title,
        text: text,
        tone: Tone.failed,
        thread: const [.done, .current, .waiting, .waiting],
      ),
    };
  }
}

/// This iPhone, the Mac, and how far the two are.
class _Between extends StatelessWidget {
  const _Between(this.thread, {required this.tone});

  final List<Segment> thread;
  final Tone tone;

  @override
  Widget build(BuildContext context) {
    final color = Palette.of(context).shades(tone).onTint;
    return ExcludeSemantics(
      child: Padding(
        padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.section),
        child: Row(
          spacing: Space.gutter,
          children: [
            GlyphIcon(Glyph.phone, size: 40, color: color),
            Expanded(child: GoalThread(thread, tone: tone)),
            GlyphIcon(Glyph.mac, size: 56, color: color),
          ],
        ),
      ),
    );
  }
}
