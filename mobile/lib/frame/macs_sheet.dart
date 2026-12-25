import 'package:flutter/widgets.dart';

import '../macs/mac_words.dart';
import '../parts/buttons.dart';
import '../parts/heard_first.dart';
import '../parts/press.dart';
import '../parts/sheet.dart';
import '../screens/macs/leave_sheet.dart';
import '../screens/macs/mac_pic.dart';
import '../screens/macs/mac_sheet.dart';
import '../screens/macs/three_page.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import 'frame.dart';
import 'lost.dart';
import 'reach_sheet.dart';

/// Opens the Macs sheet, and says which Macs the screen is about when there's more than one.
class MacsButton extends StatelessWidget {
  const MacsButton({super.key, this.only, this.choose});

  /// The Mac it says, for a page with a choice of its own. With `choose`.
  final MacStore? only;
  final ValueChanged<MacStore?>? choose;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), isMany = frame.macs.all.length > 1;
    final name = (choose == null ? frame.only : only)?.name ?? 'All Macs';
    final button = BarPill(
      isMany ? name : null,
      id: 'macs',
      glyph: Glyph.mac,
      label: isMany ? 'Macs, $name' : 'Mac',
      onTap: () => openSheet<void>(context, (_) => MacsSheet(only: only, choose: choose)).ignore(),
    );
    return isMany ? button : Transform.translate(offset: const Offset(Space.related, 0), child: button);
  }
}

/// What the sheet shows. Each takes the place of the one before, so there's never a sheet over a sheet.
enum _View { all, mac, leave, reach }

/// Chooses which Macs the tabs are about, opens each of them, and connects more.
class MacsSheet extends StatefulWidget {
  const MacsSheet({super.key, this.only, this.choose, this.mac});

  final MacStore? only;

  /// Takes the choice instead of the tabs. Then the sheet is only that.
  final ValueChanged<MacStore?>? choose;

  /// The one it opens on, back from its name and picture.
  final MacStore? mac;

  @override
  State<MacsSheet> createState() => _MacsSheetState();
}

class _MacsSheetState extends State<MacsSheet> {
  late MacStore? _mac = widget.mac;
  late var _view = _mac == null ? _View.all : _View.mac;

  /// The part of a Mac's sheet that VoiceOver returns to. Null for its title.
  late MacPart? _part = _mac == null ? null : MacPart.face;

  void _show(_View view, {MacStore? mac, MacPart? part}) => setState(() {
    _view = view;
    _mac = mac ?? _mac;
    _part = part;
  });

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), mac = _mac;
    // Disconnected from the Mac. On its way out the sheet stays as it was.
    final isOver = !frame.macs.all.contains(mac) && (ModalRoute.of(context)?.isCurrent ?? true);
    if (mac == null || isOver) return _all(context);
    return switch (_view) {
      _View.all => _all(context),
      _View.mac => MacSheet(
        mac,
        key: ValueKey((_view, mac.id)),
        heard: _part,
        back: () => _show(_View.all),
        leave: () => _show(_View.leave),
        reach: () {
          frame.tailscaleWasOffered();
          _show(_View.reach);
        },
      ),
      _View.leave => LeaveSheet(mac, back: () => _show(_View.mac, part: MacPart.leave)),
      _View.reach => ReachSheet(mac: mac, over: () => _show(_View.mac, part: MacPart.reach)),
    };
  }

  Widget _all(BuildContext context) {
    final frame = Frame.of(context), macs = frame.macs, choose = widget.choose, isMany = macs.all.length > 1;
    final only = choose == null ? frame.only : widget.only;
    void take(MacStore? mac) {
      Haptic.choose.play();
      Navigator.of(context).pop();
      choose == null ? frame.showOnly(mac) : choose(mac);
    }

    return SheetFrame(
      isMany ? 'Macs' : 'Mac',
      key: const ValueKey(_View.all),
      id: 'macs',
      children: [
        _group('macs.list', [
          if (isMany)
            Choice(
              'All Macs',
              id: 'macs.list.all',
              glyph: Glyph.needs,
              isWide: true,
              isChosen: only == null,
              onTap: () => take(null),
            ),
          _group('macs.list.mac', [
            for (final mac in macs.all)
              _group('mac-${mac.id}', [
                _MacChoice(
                  mac,
                  isChosen: isMany ? only == mac : null,
                  isHeard: mac == _mac,
                  onTap: isMany || choose != null ? () => take(mac) : null,
                  onMore: choose == null ? () => _show(_View.mac, mac: mac) : null,
                ),
              ]),
          ]),
        ]),
        if (choose == null) ...[
          const SheetRule(),
          _group('macs.more', [
            Choice(
              'Hours, usage and alerts',
              id: 'macs.more.three',
              glyph: Glyph.gauge,
              isWide: true,
              trouble: hotUsage(macs),
              leads: true,
              onTap: () {
                Navigator.of(context).pop();
                frame.push(const ThreePlace());
              },
            ),
            Choice(
              isMany ? 'Connect a Mac' : 'Connect another Mac',
              id: 'macs.more.connect',
              glyph: Glyph.plus,
              isWide: true,
              onTap: frame.connect,
            ),
          ]),
        ],
      ],
    );
  }

  static Widget _group(String id, List<Widget> children) => Semantics(
    identifier: id,
    container: true,
    explicitChildNodes: true,
    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: children),
  );
}

/// A Mac to show work from, and at its end what opens the Mac itself. A single one is only opened.
class _MacChoice extends StatelessWidget {
  const _MacChoice(
    this.mac, {
    required this.isChosen,
    required this.isHeard,
    required this.onTap,
    required this.onMore,
  });

  final MacStore mac;
  final bool? isChosen;

  /// VoiceOver goes to what opens it, back from its own sheet.
  final bool isHeard;
  final VoidCallback? onTap;

  /// Null where the sheet is only a filter.
  final VoidCallback? onMore;

  @override
  Widget build(BuildContext context) {
    final name = Frame.of(context).macs.fullName(mac), isOne = isChosen == null;
    final isLost = mac.isGone && !mac.isElsewhere;
    final row = Choice(
      name,
      id: 'macs.list.mac.row',
      picture: MacPic.of(context, mac, isRaised: true),
      about: isLost ? null : mac.doing,
      trouble: isLost ? mac.doing : null,
      isChosen: isChosen,
      label: isOne && onMore != null ? '$name, ${mac.doing}. More about this Mac' : null,
      opens: isOne && onMore != null,
      onTap: onTap ?? onMore,
      beside: isOne || onMore == null
          ? null
          : HeardFirst(
              isOn: isHeard,
              child: Press(
                id: 'macs.list.mac.row.open',
                label: 'More about $name',
                onTap: onMore,
                corner: Measure.round / 2,
                builder: (context, isPressed) => Container(
                  width: 48,
                  height: 48,
                  alignment: Alignment.center,
                  decoration: BoxDecoration(
                    color: isPressed ? Palette.of(context).sunken : null,
                    shape: BoxShape.circle,
                  ),
                  child: GlyphIcon(Glyph.more, color: Palette.of(context).text),
                ),
              ),
            ),
    );
    return HeardFirst(isOn: isHeard && isOne, child: row);
  }
}
