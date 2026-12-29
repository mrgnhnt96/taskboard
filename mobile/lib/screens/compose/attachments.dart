import 'package:flutter/semantics.dart';
import 'dart:io';

import 'package:flutter/widgets.dart';

import '../../compose/attached.dart';
import '../../compose/attaching.dart';
import '../../compose/picker.dart';
import '../../frame/attached_file.dart';
import '../../models/work.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/press.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Where something to attach comes from. Closes with the one that was chosen.
class AttachSheet extends StatelessWidget {
  const AttachSheet(this.composer, {super.key});

  final Attaching composer;

  @override
  Widget build(BuildContext context) {
    final isLarge = Room.of(context).isLargeText;
    Choice from(PickFrom from, String title, Glyph glyph, {String? at}) => Choice(
      title,
      id: 'attach-${from.name}',
      glyph: glyph,
      at: isLarge ? null : at,
      about: isLarge ? at : null,
      onTap: () => Navigator.of(context).pop(from),
    );
    return SheetFrame(
      'Attach',
      id: 'attaching',
      children: [
        if (composer.copied case final copied?)
          from(
            PickFrom.paste,
            copied == Copied.picture ? 'Paste the copied picture' : 'Paste the copied file',
            Glyph.paste,
          ),
        from(PickFrom.photos, 'Photos', Glyph.photos),
        from(PickFrom.camera, 'Camera', Glyph.camera),
        from(PickFrom.files, 'Files', Glyph.file, at: 'Up to ${Attached.sizeOf(Attached.limit)}'),
      ],
    );
  }
}

/// What's attached, under the words, and what there is to say about it.
class Attachments extends StatelessWidget {
  const Attachments(
    this.composer, {
    super.key,
    required this.onPick,
    this.padding = const EdgeInsets.fromLTRB(Space.gutter, Space.related, Space.gutter, Space.item),
  });

  final Attaching composer;

  /// Picks another from the same place.
  final ValueChanged<PickFrom> onPick;
  final EdgeInsets padding;

  @override
  Widget build(BuildContext context) {
    final all = composer.attached, note = _note();
    return Padding(
      padding: padding,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: Space.related,
        children: [
          if (all.isNotEmpty)
            Wrap(
              spacing: Space.related,
              runSpacing: Space.related,
              children: [
                for (final (place, one) in all.indexed)
                  _Tile(composer, one, place + 1, key: ValueKey(one.id), isGoing: composer.sendingAt == place),
              ],
            ),
          ?note,
        ],
      ),
    );
  }

  Widget? _note() {
    Notice notice(String words, {Tone tone = Tone.failed, Glyph glyph = Glyph.stop, Widget? action}) =>
        Notice(words, id: 'attach-note', tone: tone, glyph: glyph, actions: [?action]);
    LinkWords another(PickFrom from) => LinkWords('Pick another', id: 'pick-another', onTap: () => onPick(from));
    return switch (composer.attachNote) {
      null => null,
      TookOff(:final one) => notice(
        '${one.said} removed.',
        tone: Tone.idle,
        glyph: Glyph.bin,
        action: LinkWords('Undo', id: 'undo-remove', onTap: composer.isSending ? null : composer.putBack),
      ),
      TooBigNote(:final all, :final from) => notice(switch (all) {
        [final one] =>
          '${one.name == null ? 'That' : '“${one.name}”'} is ${Attached.sizeOf(one.bytes)}. '
              'A file can be up to ${Attached.sizeOf(Attached.limit)}.',
        _ => '${all.length} were too big. A file can be up to ${Attached.sizeOf(Attached.limit)}.',
      }, action: from == PickFrom.paste ? null : another(from)),
      FullNote() => notice('It takes up to ${Attached.most} pictures and files.'),
      PickNote(trouble: PickTrouble.cameraOff) => notice(
        'The camera is off for Taskboard.',
        action: LinkWords('Open Settings', id: 'camera-settings', onTap: () => Phone.open(Phone.settings)),
      ),
      PickNote(trouble: PickTrouble.noCamera) => notice('The camera isn’t available right now.'),
      PickNote(trouble: PickTrouble.unreadable || PickTrouble.tooMany) => notice('That couldn’t be read.'),
    };
  }
}

/// A picture, or a file by its name. Pressed, it opens.
class _Tile extends StatelessWidget {
  const _Tile(this.composer, this.one, this.number, {super.key, required this.isGoing});

  static const _side = 52.0;

  final Attaching composer;
  final Attached one;
  final int number;

  /// It's on its way to the Mac.
  final bool isGoing;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isHeld = composer.isSending;
    final open = Press(
      id: 'attached-$number',
      label: '${one.title}, ${one.about}',
      corner: Corner.control,
      onTap: isHeld ? null : () => openSheet<void>(context, (_) => AttachedSheet(composer, one)).ignore(),
      builder: (_, _) => one.isPicture
          ? _Picture(composer.pathOf(one), side: _side)
          : Padding(
              padding: EdgeInsets.fromLTRB(Space.item, Space.inside, isHeld ? Space.item : 0, Space.inside),
              child: Row(
                mainAxisSize: MainAxisSize.min,
                spacing: Space.related,
                children: [
                  GlyphIcon(Glyph.file, color: palette.faint),
                  Flexible(
                    child: Column(
                      mainAxisSize: MainAxisSize.min,
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        Words(one.title, TypeStyle.metaStrong, color: palette.text, maxLines: 1),
                        Words(one.about, TypeStyle.meta, color: palette.faint, maxLines: 1),
                      ],
                    ),
                  ),
                ],
              ),
            ),
    );
    return AnimatedContainer(
      duration: Motion.isStill(context) ? Duration.zero : Motion.press.duration,
      constraints: const BoxConstraints(minHeight: _side),
      decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(Corner.control)),
      foregroundDecoration: BoxDecoration(
        borderRadius: BorderRadius.circular(Corner.control),
        border: isGoing ? Border.all(color: palette.working.color, width: 2) : null,
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Flexible(child: open),
          if (!isHeld)
            Press(
              id: 'remove-$number',
              label: 'Remove ${one.title}',
              corner: Corner.control,
              onTap: () => composer.takeOff(one),
              builder: (_, _) => SizedBox(
                width: Measure.hit,
                height: _side,
                child: Center(child: GlyphIcon(Glyph.no, size: 20, color: palette.faint)),
              ),
            ),
        ],
      ),
    );
  }
}

class _Picture extends StatelessWidget {
  const _Picture(this.path, {required this.side});

  final String path;
  final double side;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Container(
      width: side,
      height: side,
      clipBehavior: Clip.antiAlias,
      decoration: BoxDecoration(borderRadius: BorderRadius.circular(Corner.control)),
      foregroundDecoration: BoxDecoration(
        borderRadius: BorderRadius.circular(Corner.control),
        border: Border.all(color: palette.divider),
      ),
      child: Image.file(
        File(path),
        fit: BoxFit.cover,
        cacheWidth: (side * 2 * MediaQuery.devicePixelRatioOf(context)).round(),
        excludeFromSemantics: true,
        errorBuilder: (_, _, _) => Center(child: GlyphIcon(Glyph.photos, color: palette.faint)),
      ),
    );
  }
}

/// One that's attached, larger.
class AttachedSheet extends StatefulWidget {
  const AttachedSheet(this.composer, this.one, {super.key});

  final Attaching composer;
  final Attached one;

  @override
  State<AttachedSheet> createState() => _AttachedSheetState();
}

class _AttachedSheetState extends State<AttachedSheet> {
  /// Fetches one that's only on its Mac.
  final _file = AttachedFile();

  @override
  void dispose() {
    _file.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(listenable: _file, builder: (context, _) => _sheet(context));

  Widget _sheet(BuildContext context) {
    final AttachedSheet(:composer, :one) = widget;
    final canOpen = switch (one.there?.one) {
      Attachment(url: null, file: null) => false,
      _ => !one.isPicture,
    };
    final palette = Palette.of(context), high = MediaQuery.sizeOf(context).height * .42;
    return SheetFrame(
      one.title,
      id: 'attached',
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter),
          child: one.isPicture
              ? Container(
                  constraints: BoxConstraints(maxHeight: high < 320 ? high : 320),
                  clipBehavior: Clip.antiAlias,
                  decoration: BoxDecoration(color: Palette.media, borderRadius: BorderRadius.circular(Corner.control)),
                  child: Image.file(
                    File(composer.pathOf(one)),
                    fit: BoxFit.contain,
                    semanticLabel: one.title,
                    errorBuilder: (_, _, _) => const SizedBox(height: Measure.button),
                  ),
                )
              : Words(one.about, TypeStyle.body, color: palette.prose),
        ),
        if (_file.trouble case (:final words, of: _, canTryAgain: _))
          Padding(
            padding: const EdgeInsets.fromLTRB(Space.gutter, Space.item, Space.gutter, 0),
            child: Notice(words, id: 'file-trouble', tone: Tone.failed, glyph: Glyph.stop),
          ),
        Padding(
          padding: const EdgeInsets.fromLTRB(Space.gutter, Space.gutter, Space.gutter, 0),
          child: ButtonRow([
            Pill(
              'Remove',
              id: 'attached-remove',
              look: PillLook.danger,
              onTap: () {
                Navigator.of(context).pop();
                composer.takeOff(one);
              },
            ),
            if (canOpen)
              Pill(
                _file.opening == null ? 'Open' : 'Opening…',
                id: 'attached-open',
                glyph: Glyph.leaves,
                onTap: _file.opening == null ? _open : null,
              ),
          ]),
        ),
      ],
    );
  }

  Future<void> _open() async {
    final AttachedSheet(:composer, :one) = widget;
    if (one.there case final there?) {
      final mac = composer.macOf(one);
      if (mac != null) await _file.open(there.one, mac);
      return;
    }
    final data = composer.read(one);
    if (data != null) await Phone.show(data, title: one.name, mime: 'application/octet-stream');
  }
}

/// Which of the pictures and files is going, and Stop.
class SendingFiles extends StatelessWidget {
  const SendingFiles(this.composer, {super.key, this.isInBar = true});

  final Attaching composer;
  final bool isInBar;

  @override
  Widget build(BuildContext context) {
    final all = composer.attached, place = composer.sendingAt ?? 0;
    return Row(
      spacing: Space.item,
      children: [
        Expanded(
          child: Semantics(
            identifier: 'sending',
            container: true,
            liveRegion: true,
            child: Words(
              all.length == 1 ? 'Sending ${Attached.count(all)}' : 'Sending ${place + 1} of ${all.length}',
              TypeStyle.strong,
              color: Palette.of(context).working.color,
            ),
          ),
        ),
        Pill('Stop', id: 'stop-sending', isInBar: isInBar, onTap: composer.stopSending),
      ],
    );
  }
}

/// Says how many came, for whoever can't see them.
void announceAttached(BuildContext context, Iterable<Attached> came) {
  if (came.isEmpty) return;
  final words = '${Attached.count(came)} attached';
  SemanticsService.sendAnnouncement(View.of(context), words, Directionality.of(context)).ignore();
}
