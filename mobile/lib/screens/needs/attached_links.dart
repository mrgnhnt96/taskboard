import 'package:flutter/widgets.dart';

import '../../frame/attached_file.dart';
import '../../frame/page_frame.dart';
import '../../models/work.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../store/contents.dart';
import '../../store/listing.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'long_text.dart';

/// What's attached to it that can be opened.
class AttachedLinks extends StatefulWidget {
  const AttachedLinks(this.matter, {super.key}) : isDesign = false;

  /// The design itself. Its text is there when nothing is attached.
  const AttachedLinks.design(this.matter, {super.key}) : isDesign = true;

  final Matter matter;
  final bool isDesign;

  @override
  State<AttachedLinks> createState() => _AttachedLinksState();
}

class _AttachedLinksState extends State<AttachedLinks> {
  late final Listing<Attachment>? _attached = switch (widget.matter.item.ref) {
    final ref? => widget.matter.mac.attachments(ref),
    null => null,
  };
  final _file = AttachedFile();

  @override
  void dispose() {
    _attached?.dispose();
    _file.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: Listenable.merge([_attached, _file]),
    builder: (context, _) {
      final links = [
        for (final one in _attached?.rows ?? const <Attachment>[])
          if (one.url != null || one.file != null) one,
      ];
      final item = widget.matter.item;
      if (links.isEmpty) return widget.isDesign && !item.text.isBlank ? Prose(item.text) : const SizedBox.shrink();
      final rows = Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final one in links)
            _Link(
              one,
              _file,
              widget.matter,
              title: widget.isDesign ? 'Open the full design' : 'Open ${one.title}',
              about: widget.isDesign ? one.title : null,
            ),
        ],
      );
      return widget.isDesign ? rows : PageSection(child: rows);
    },
  );
}

/// The pictures and files that went with the answer.
class SentFiles extends StatefulWidget {
  const SentFiles(this.matter, {super.key});

  final Matter matter;

  @override
  State<SentFiles> createState() => _SentFilesState();
}

class _SentFilesState extends State<SentFiles> {
  final _file = AttachedFile();

  @override
  void dispose() {
    _file.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: _file,
    builder: (context, _) => Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final one in widget.matter.heldFiles) _Link(one, _file, widget.matter, title: 'Open ${one.title}'),
      ],
    ),
  );
}

/// One that opens, and why it didn't.
class _Link extends StatelessWidget {
  const _Link(this.one, this.file, this.matter, {required this.title, this.about});

  final Attachment one;
  final AttachedFile file;
  final Matter matter;
  final String title;
  final String? about;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isOpening = file.opening == one.id;
    void open() => file.open(one, matter.mac).ignore();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Press(
          id: 'open-${one.id}',
          onTap: open,
          builder: (_, isPressed) => Container(
            constraints: const BoxConstraints(minHeight: Measure.button),
            color: isPressed ? palette.sunken : null,
            child: Row(
              spacing: Space.item,
              children: [
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Words(title, TypeStyle.strong, color: palette.link),
                      if (isOpening || about != null)
                        Words(isOpening ? 'Opening…' : about!, TypeStyle.meta, color: palette.faint),
                    ],
                  ),
                ),
                GlyphIcon(Glyph.leaves, size: 20, color: palette.link),
              ],
            ),
          ),
        ),
        if (file.trouble case (:final of, :final words, :final canTryAgain) when of == one.id)
          Row(
            spacing: Space.item,
            children: [
              Expanded(
                child: Semantics(
                  identifier: 'file-trouble',
                  container: true,
                  liveRegion: true,
                  child: Words(words, TypeStyle.meta, color: palette.shades(Tone.failed).color),
                ),
              ),
              if (canTryAgain) LinkWords('Open again', id: 'open-again', onTap: open),
            ],
          ),
      ],
    );
  }
}
