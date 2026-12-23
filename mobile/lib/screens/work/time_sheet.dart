import 'package:flutter/widgets.dart';

import '../../frame/times.dart';
import '../../needs/back.dart';
import '../../parts/buttons.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../work/start_time.dart';
import 'desked.dart';

/// Asks when a goal or a task starts by itself. Its Mac keeps the time.
Future<void> openStartTime(
  BuildContext context,
  MacStore mac, {
  required bool isGoal,

  /// The time it has.
  required String? startAt,
  required ValueSetter<DateTime> onSet,

  /// Null when there's none to remove.
  required VoidCallback? onDrop,
}) => openSheet(context, (_) => _TimeSheet(mac, isGoal: isGoal, now: minuteOf(startAt), onSet: onSet, onDrop: onDrop));

class _TimeSheet extends StatefulWidget {
  const _TimeSheet(this.mac, {required this.isGoal, required this.now, required this.onSet, required this.onDrop});

  final MacStore mac;
  final bool isGoal;
  final DateTime? now;
  final ValueSetter<DateTime> onSet;
  final VoidCallback? onDrop;

  @override
  State<_TimeSheet> createState() => _TimeSheetState();
}

class _TimeSheetState extends State<_TimeSheet> {
  static const _days = 7;

  var _picks = false;
  var _hasPassed = false;
  late final DateTime _today;
  late int _day, _hour, _quarter, _half;

  String get _verb => widget.isGoal ? 'Run' : 'Start';

  @override
  void initState() {
    super.initState();
    final mac = widget.mac, now = mac.itsNow;
    _today = DateTime(now.year, now.month, now.day);
    final at = switch (widget.now) {
      final at? when mac.isAhead(at) && daysTo(at, from: _today) < _days => at,
      _ => mac.nextQuarter,
    };
    _day = daysTo(at, from: _today);
    _hour = at.hour % 12;
    _quarter = at.minute ~/ 15;
    _half = at.hour ~/ 12;
  }

  DateTime get _picked => DateTime(_today.year, _today.month, _today.day + _day, _hour + _half * 12, _quarter * 15);

  void _set(DateTime at) {
    // The sheet may have been open for a while.
    if (!widget.mac.isAhead(at)) {
      Haptic.refused.play();
      return setState(() => _hasPassed = true);
    }
    Navigator.pop(context);
    widget.onSet(at);
  }

  @override
  Widget build(BuildContext context) => _picks ? _wheel(context) : _usual(context);

  Widget _usual(BuildContext context) {
    final mac = widget.mac, now = widget.now, morning = mac.morning, morningAt = mac.startWordsAt(morning.at);
    final isTomorrow = daysTo(morning.at, from: _today) == 1;
    final usual = [
      if (mac.tonight case final at?) ('Tonight', 'tonight', at, clockWords(at)),
      (
        switch (morning.isWorkHours) {
          true when isTomorrow => 'Tomorrow, when work hours start',
          true => 'When work hours start',
          false => 'Tomorrow morning',
        },
        'morning',
        morning.at,
        isTomorrow ? clockWords(morning.at) : morningAt,
      ),
    ];
    final isUsual = usual.any((one) => one.$3 == now);
    return SheetFrame(
      now == null ? '$_verb later' : 'Change start time',
      id: 'start-time',
      children: [
        for (final (words, id, at, clock) in usual)
          Choice(
            words,
            id: 'start-$id',
            glyph: Glyph.clock,
            at: clock,
            isChosen: now == null ? null : at == now,
            onTap: () => _set(at),
          ),
        Choice(
          'Pick a time',
          id: 'start-pick',
          glyph: Glyph.clock,
          at: now == null || isUsual ? null : mac.startWordsAt(now),
          isChosen: now == null ? null : !isUsual,
          leads: true,
          onTap: () => setState(() {
            _picks = true;
            _hasPassed = false;
          }),
        ),
        if (_hasPassed) const _Passed(),
        if (widget.onDrop case final drop?) ...[
          Container(
            height: 1,
            margin: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
            color: Palette.of(context).divider,
          ),
          Choice(
            'Remove the start time',
            id: 'start-remove',
            glyph: Glyph.no,
            onTap: () {
              Navigator.pop(context);
              drop();
            },
          ),
        ],
      ],
    );
  }

  Widget _wheel(BuildContext context) {
    final days = [
      for (var day = 0; day < _days; day++)
        switch (day) {
          0 => 'Today',
          1 => 'Tomorrow',
          _ => dayWords(DateTime(_today.year, _today.month, _today.day + day)),
        },
    ];
    void turn(VoidCallback change) => setState(() {
      change();
      _hasPassed = false;
    });
    return SheetFrame(
      'Pick a time',
      id: 'pick-time',
      back: () => setState(() => _picks = false),
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Row(
                children: [
                  _Wheel('Day', days, _day, id: 'wheel-day', flex: 5, isFirst: true, onTurn: (to) => turn(() => _day = to)),
                  _Wheel('Hour', const [
                    '12', '1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11', //
                  ], _hour, id: 'wheel-hour', onTurn: (to) => turn(() => _hour = to)),
                  _Wheel('Minute', const [
                    '00', '15', '30', '45', //
                  ], _quarter, id: 'wheel-minute', onTurn: (to) => turn(() => _quarter = to)),
                  _Wheel('AM or PM', const [
                    'AM', 'PM', //
                  ], _half, id: 'wheel-half', isLast: true, onTurn: (to) => turn(() => _half = to)),
                ],
              ),
              if (_hasPassed) const _Passed(),
              const SizedBox(height: Space.gutter),
              Pill(
                '$_verb at ${widget.mac.startWordsAt(_picked)}',
                id: 'start-set',
                look: PillLook.main,
                glyph: Glyph.face,
                hint: asksForFace,
                onTap: () => _set(_picked),
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _Passed extends StatelessWidget {
  const _Passed();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.fromLTRB(Space.gutter, Space.related, Space.gutter, 0),
    child: Semantics(
      identifier: 'start-passed',
      container: true,
      liveRegion: true,
      child: Words(
        'That time has passed. Pick a later one.',
        TypeStyle.meta,
        color: Palette.of(context).failed.color,
      ),
    ),
  );
}

/// One of the parts of a time. VoiceOver moves it a step at a time.
class _Wheel extends StatefulWidget {
  const _Wheel(
    this.name,
    this.all,
    this.chosen, {
    required this.id,
    required this.onTurn,
    this.flex = 3,
    this.isFirst = false,
    this.isLast = false,
  });

  final String name;
  final String id;
  final List<String> all;
  final int chosen;
  final ValueSetter<int> onTurn;
  final int flex;
  final bool isFirst;
  final bool isLast;

  @override
  State<_Wheel> createState() => _WheelState();
}

class _WheelState extends State<_Wheel> {
  late final _scroll = FixedExtentScrollController(initialItem: widget.chosen);

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  void _step(int by) => _scroll.jumpToItem(widget.chosen + by);

  void _go(int place) {
    if (Motion.isStill(context)) return _scroll.jumpToItem(place);
    _scroll.animateToItem(place, duration: Motion.move.duration, curve: Motion.move.curve).ignore();
  }

  @override
  Widget build(BuildContext context) {
    final _Wheel(:all, :chosen) = widget;
    final palette = Palette.of(context);
    final high = MediaQuery.textScalerOf(context).scale(Measure.hit).clamp(Measure.hit, 72.0);
    final end = const Radius.circular(Corner.tag);
    return Expanded(
      flex: widget.flex,
      child: Semantics(
        identifier: widget.id,
        container: true,
        label: widget.name,
        value: all[chosen],
        increasedValue: chosen + 1 < all.length ? all[chosen + 1] : null,
        decreasedValue: chosen > 0 ? all[chosen - 1] : null,
        onIncrease: chosen + 1 < all.length ? () => _step(1) : null,
        onDecrease: chosen > 0 ? () => _step(-1) : null,
        excludeSemantics: true,
        child: SizedBox(
          height: high * (Room.of(context).isShort ? 3 : 4.5),
          child: Stack(
            alignment: Alignment.center,
            children: [
              Container(
                height: high,
                decoration: BoxDecoration(
                  color: palette.sunken,
                  borderRadius: BorderRadius.horizontal(
                    left: widget.isFirst ? end : Radius.zero,
                    right: widget.isLast ? end : Radius.zero,
                  ),
                ),
              ),
              ListWheelScrollView.useDelegate(
                controller: _scroll,
                itemExtent: high,
                physics: const FixedExtentScrollPhysics(),
                // Flat: it only fades.
                perspective: .0001,
                diameterRatio: 100,
                overAndUnderCenterOpacity: .55,
                onSelectedItemChanged: (place) {
                  Haptic.choose.play();
                  widget.onTurn(place);
                },
                childDelegate: ListWheelChildBuilderDelegate(
                  childCount: all.length,
                  builder: (_, place) => GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTap: () => _go(place),
                    child: Center(
                      child: Words(
                        all[place],
                        place == chosen ? TypeStyle.strong : TypeStyle.body,
                        color: palette.text,
                        maxLines: 1,
                        isTabular: true,
                      ),
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
