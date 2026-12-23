import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../needs/draft.dart';
import '../../needs/look.dart';
import '../../needs/matter.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import 'bits.dart';
import 'later_sheet.dart';
import 'lead.dart';
import 'matter_page.dart';

/// One of what waits, after the first. A swipe to the left puts it off.
class NeedsRow extends StatefulWidget {
  const NeedsRow(this.matter, {super.key, required this.swiped, required this.onLater});

  final Matter matter;

  /// The id of the one row that's swiped open.
  final ValueNotifier<String?> swiped;

  /// Later was opened, so the row may leave the list.
  final VoidCallback onLater;

  @override
  State<NeedsRow> createState() => _NeedsRowState();
}

class _NeedsRowState extends State<NeedsRow> with SingleTickerProviderStateMixin {
  static const _width = 96.0;

  /// How far it's open, from 0 to 1.
  late final _open = AnimationController(vsync: this);

  Matter get _matter => widget.matter;
  bool get _canPutOff => _matter.canPutOff && !_matter.isOff;

  @override
  void initState() {
    super.initState();
    widget.swiped.addListener(_swiped);
  }

  @override
  void dispose() {
    widget.swiped.removeListener(_swiped);
    _open.dispose();
    super.dispose();
  }

  void _swiped() => _settle(widget.swiped.value == _matter.id);

  void _settle(bool isOpen) {
    final to = isOpen ? 1.0 : 0.0;
    if (_open.value == to) return;
    Motion.isStill(context)
        ? _open.value = to
        : _open.animateTo(to, duration: Motion.move.duration, curve: Motion.move.curve).ignore();
  }

  void _dragged(double by) {
    if (!_canPutOff) return;
    if (widget.swiped.value != _matter.id) widget.swiped.value = null;
    _open.value -= by / _width;
  }

  void _letGo(double speed) {
    final isOpen = _canPutOff && (speed.abs() > 300 ? speed < 0 : _open.value > .5);
    if (isOpen) widget.swiped.value = _matter.id;
    if (!isOpen && widget.swiped.value == _matter.id) widget.swiped.value = null;
    _settle(isOpen);
  }

  void _later() {
    widget.swiped.value = null;
    _settle(false);
    widget.onLater();
    openLater(context, _matter).ignore();
  }

  void _tapped() {
    if (_open.value > 0) {
      widget.swiped.value = null;
      _settle(false);
    } else {
      Frame.read(context).push(MatterPlace.of(_matter));
    }
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _matter,
    builder: (context, _) {
      final item = _matter.item, isWaiting = _matter.outcome == null;
      final row = ItemRow(
        id: rowId(item),
        glyph: _matter.glyph,
        tone: _matter.tone,
        title: Said.plain(item.headline),
        about: isWaiting
            ? About(
                null,
                rest: [_matter.state, ?item.project, ?Frame.of(context).nameOf(_matter.mac)].join(' · '),
              )
            : About(_matter.state, tone: _matter.tone),
        hint: item.kind.opening,
        actions: _canPutOff ? {'Later': _later} : null,
        onTap: isWaiting ? _tapped : null,
      );
      return Semantics(
        identifier: 'mac-${_matter.mac.id}',
        container: true,
        explicitChildNodes: true,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            GestureDetector(
              onHorizontalDragUpdate: _canPutOff ? (drag) => _dragged(drag.primaryDelta ?? 0) : null,
              onHorizontalDragEnd: _canPutOff ? (drag) => _letGo(drag.primaryVelocity ?? 0) : null,
              onHorizontalDragCancel: _canPutOff ? () => _letGo(0) : null,
              child: ClipRect(
                child: AnimatedBuilder(
                  animation: _open,
                  child: row,
                  builder: (context, row) {
                    // Past the tabs when they're at the side.
                    final width = _width + Sides.of(context).right - Space.gutter;
                    return Stack(
                      children: [
                        Transform.translate(offset: Offset(-_open.value * width, 0), child: row),
                        if (_open.value > 0)
                          Positioned(
                            top: 0,
                            bottom: 0,
                            right: (_open.value - 1) * width,
                            width: width,
                            child: _LaterButton(onTap: _later),
                          ),
                      ],
                    );
                  },
                ),
              ),
            ),
            if (_matter.deed.failure != null)
              Padding(
                padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.related),
                child: DeedNotice(_matter.deed, isOff: _matter.isOff),
              ),
          ],
        ),
      );
    },
  );
}

class _LaterButton extends StatelessWidget {
  const _LaterButton({required this.onTap});

  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: 'later',
      onTap: onTap,
      builder: (_, isPressed) => ColoredBox(
        color: palette.goal.color,
        child: Opacity(
          opacity: isPressed ? .7 : 1,
          child: Align(
            alignment: Alignment.centerLeft,
            child: SizedBox(
              width: _NeedsRowState._width,
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: Space.inside,
                children: [
                  GlyphIcon(Glyph.clock, color: palette.onStatus),
                  Words('Later', TypeStyle.metaStrong, color: palette.onStatus, most: 22),
                ],
              ),
            ),
          ),
        ),
      ),
    );
  }
}
