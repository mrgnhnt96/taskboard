import 'package:clock/clock.dart';
import 'package:flutter/widgets.dart';

import '../../frame/attached_file.dart';
import '../../frame/times.dart';
import '../../models/work.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../store/listing.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../needs/more_rows.dart';

/// What's attached to a goal or a task. A web link opens in the browser, a file is read from its Mac first.
class AttachmentRows extends StatelessWidget {
  const AttachmentRows(this.list, {super.key, required this.mac, required this.file, this.hasSides = true});

  final Listing<Attachment> list;
  final MacStore mac;
  final AttachedFile file;

  /// Off in a section, which keeps clear of the edges itself.
  final bool hasSides;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([list, file]),
    builder: (context, _) {
      final rows = list.rows;
      if (rows.isEmpty) {
        if (!list.isLoaded && !list.isUnreadable) return const SkeletonRows(count: 2);
        return QuietBlock(list.isUnreadable ? 'The attachments can’t be read' : 'No attachments');
      }
      return Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final one in rows) ..._row(context, one),
          if (list.hasMore) MoreRows(list.more, key: ValueKey(rows.length), child: const SkeletonRows(count: 1)),
        ],
      );
    },
  );

  static (Glyph, String) _kind(String kind) => switch (kind) {
    'design' => (Glyph.design, 'Design'),
    'proposal' => (Glyph.doc, 'Proposal'),
    'results' => (Glyph.doc, 'Results'),
    'evidence' => (Glyph.doc, 'Proof'),
    _ => (Glyph.doc, 'Document'),
  };

  List<Widget> _row(BuildContext context, Attachment one) {
    final palette = Palette.of(context), sides = hasSides ? Sides.of(context) : EdgeInsets.zero;
    final (glyph, kind) = _kind(one.kind);
    final canOpen = one.url != null || one.file != null, isOpening = file.opening == one.id;
    void open() => file.open(one, mac).ignore();
    Widget row(bool isPressed) => Container(
      constraints: const BoxConstraints(minHeight: Measure.button),
      color: isPressed ? palette.sunken : null,
      padding: sides + const EdgeInsets.symmetric(vertical: Space.related),
      child: Row(
        spacing: Space.item,
        children: [
          GlyphIcon(glyph, color: palette.faint),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Words(one.title, TypeStyle.strong, color: palette.text),
                Words(
                  isOpening ? 'Opening…' : [kind, timeWords(one.at, now: clock.now())].join(' · '),
                  TypeStyle.meta,
                  color: palette.faint,
                ),
              ],
            ),
          ),
          if (canOpen) GlyphIcon(Glyph.leaves, size: 20, color: palette.faint),
        ],
      ),
    );
    final id = 'attachment-${one.id}';
    return [
      if (canOpen)
        Press(
          id: id,
          onTap: isOpening ? null : open,
          hint: one.url != null ? 'Opens in the browser' : null,
          builder: (_, isPressed) => row(isPressed),
        )
      else
        MergeSemantics(child: Semantics(identifier: id, container: true, child: row(false))),
      if (file.trouble case (:final of, :final words, :final canTryAgain) when of == one.id)
        Padding(
          padding: sides + const EdgeInsets.only(left: Measure.icon + Space.item),
          child: Row(
            spacing: Space.item,
            children: [
              Expanded(
                child: Semantics(
                  identifier: 'file-trouble',
                  container: true,
                  liveRegion: true,
                  child: Words(words, TypeStyle.meta, color: palette.failed.color),
                ),
              ),
              if (canTryAgain) LinkWords('Open again', id: 'open-again', onTap: open),
            ],
          ),
        ),
    ];
  }
}
