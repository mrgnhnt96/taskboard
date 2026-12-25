import 'package:flutter/widgets.dart';

import '../../connect/mac_link.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart' hide Way;
import '../../macs/mac_words.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/fact_row.dart';
import '../../parts/heard_first.dart';
import '../../parts/sheet.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../../api/mac_error.dart';
import 'face_page.dart';
import 'mac_pic.dart';

/// The parts of a Mac's sheet that something else takes the place of, and returns to.
enum MacPart { reach, face, leave }

/// One Mac, in the Macs sheet: how it's reached, its name and picture, and disconnecting it.
class MacSheet extends StatelessWidget {
  const MacSheet(this.mac, {super.key, this.heard, required this.back, required this.leave, required this.reach});

  final MacStore mac;

  /// Where VoiceOver goes. Null for the title.
  final MacPart? heard;
  final VoidCallback back;
  final VoidCallback leave;

  /// Says how to reach it from other networks.
  final VoidCallback reach;

  @override
  Widget build(BuildContext context) {
    final hasFace = mac.record.nickname != null || mac.picture != null;
    return SheetFrame(
      Frame.of(context).macs.fullName(mac),
      id: 'mac',
      over: back,
      isHeard: heard == null,
      children: [
        _Head(mac),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
          child: _group('mac.connection', [
            // Said under its name already.
            if (!mac.isUnseen || mac.record.nickname != null) _near(context),
            HeardFirst(isOn: heard == MacPart.reach, child: _far()),
          ]),
        ),
        const SheetRule(),
        _group('mac.actions', [
          HeardFirst(
            isOn: heard == MacPart.face,
            child: Choice(
              hasFace ? 'Name and picture' : 'Name this Mac',
              id: 'mac.actions.edit',
              glyph: Glyph.pencil,
              leads: true,
              onTap: () {
                Navigator.of(context).pop();
                Frame.read(context).push(FacePlace(mac));
              },
            ),
          ),
          HeardFirst(
            isOn: heard == MacPart.leave,
            child: Choice('Disconnect', id: 'mac.actions.leave', glyph: Glyph.remove, isGrave: true, onTap: leave),
          ),
        ]),
      ],
    );
  }

  Widget _near(BuildContext context) {
    final isTrying = mac.state is Looking;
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
        null when mac.isThroughTailscale => ('You’re on another network', null),
        null => (mac.isConnected ? 'Connected' : 'Looking for it', null),
      },
    };
    return FactRow('Same network', id: 'mac.connection.near', glyph: Glyph.wifi, lines: [line], link: link);
  }

  Widget _far() {
    final isSetUp = mac.record.addresses.away != null;
    return FactRow(
      'Other networks',
      id: 'mac.connection.far',
      glyph: Glyph.away,
      lines: [
        !isSetUp
            ? 'Not set up'
            : mac.isThroughTailscale
            ? 'Connected through Tailscale'
            : 'Ready, through Tailscale',
      ],
      link: isSetUp ? null : LinkWords('Set up', id: 'set-up', onTap: reach),
    );
  }

  static Widget _group(String id, List<Widget> children) => Semantics(
    identifier: id,
    container: true,
    explicitChildNodes: true,
    child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: children),
  );
}

/// Its picture, its own name when it has a nickname, and what it's doing.
class _Head extends StatelessWidget {
  const _Head(this.mac);

  final MacStore mac;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Semantics(
      identifier: 'mac.head',
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(Space.gutter, Space.related, Space.gutter, Space.item),
        child: Row(
          spacing: Space.item,
          children: [
            Semantics(identifier: 'mac.head.picture', child: MacPic.of(context, mac, size: 56, isRaised: true)),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  if (mac.name != mac.ownName)
                    Semantics(
                      identifier: 'mac.head.own',
                      container: true,
                      child: Words(mac.ownName, TypeStyle.meta, color: palette.faint),
                    ),
                  if (_line(palette) case final line?)
                    Semantics(identifier: 'mac.head.work', container: true, child: line),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget? _line(Palette palette) {
    if (mac.isGone) {
      return Words.rich(
        TextSpan(
          children: [
            TextSpan(
              text: mac.doing,
              style: mac.isElsewhere
                  ? null
                  : TextStyle(color: palette.failed.color, fontWeight: FontWeight.w500),
            ),
            if (mac.lastHeard case final heard?) TextSpan(text: ' · $heard'),
          ],
        ),
        TypeStyle.meta,
        color: palette.faint,
      );
    }
    final words = switch (mac.mac) {
      final about? when mac.isConnected => about.work,
      _ => mac.record.nickname == null ? 'Looking for it' : null,
    };
    return words == null ? null : Words(words, TypeStyle.meta, color: palette.faint);
  }
}
