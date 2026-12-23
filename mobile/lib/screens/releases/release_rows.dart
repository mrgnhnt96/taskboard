import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../parts/each_minute.dart';
import '../../parts/rows.dart';
import '../../releases/cut.dart';
import 'release_page.dart';

/// One release in a list.
class ReleaseRow extends StatelessWidget {
  const ReleaseRow(this.one, {super.key, this.saysProject = false});

  final CutOn one;

  /// The list is about more than one project.
  final bool saysProject;

  @override
  Widget build(BuildContext context) {
    final mac = one.mac, cut = one.cut, frame = Frame.of(context);
    return Semantics(
      identifier: 'mac-${mac.id}',
      container: true,
      explicitChildNodes: true,
      child: EachMinute(
        builder: (context, now) => ItemRow(
          id: 'release-${cut.name}',
          glyph: cut.state.glyph,
          tone: cut.state.tone,
          title: cut.name,
          about: About(
            cut.words(now: now),
            tone: cut.state.tone,
            where: saysProject ? [cut.project, ?frame.nameOf(mac)].join(' · ') : null,
          ),
          onTap: () => frame.push(ReleasePlace(mac.id, project: cut.project, ref: cut.ref, name: cut.name)),
        ),
      ),
    );
  }
}
