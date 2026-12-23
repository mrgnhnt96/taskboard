import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/page_frame.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';

/// One thing's own page, with what its row already told.
class ThingPlace extends Place {
  ThingPlace(
    MacStore on, {
    required this.tab,
    required this.id,
    required this.title,
    required this.state,
    required this.glyph,
    required this.tone,
    this.ref,
    this.project,
  }) : mac = on.id;

  @override
  final FrameTab tab;
  @override
  final String mac;

  /// Its kind, as in `goal`.
  final String id;
  final String title;
  final String state;
  final Glyph glyph;
  final Tone tone;
  @override
  final String? ref;
  final String? project;

  @override
  Widget page(BuildContext context) {
    final frame = Frame.of(context), on = frame.macs[mac];
    return PageFrame(
      id: id,
      title: title,
      tone: tone,
      leave: Leave.back,
      macs: [?on],
      head: PageHead(
        title: title,
        state: state,
        glyph: glyph,
        tone: tone,
        about: [?ref, ?project, if (frame.macs.all.length > 1) ?on?.name].join(' · '),
      ),
      slivers: const [],
    );
  }
}
