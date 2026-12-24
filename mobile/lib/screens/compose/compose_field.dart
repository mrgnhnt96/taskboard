import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../compose/composer.dart';
import '../../compose/picker.dart';
import '../../frame/new_menu.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// A field that takes both typing and dictation, with the cursor kept in step.
class ComposeField extends StatefulWidget {
  const ComposeField(
    this.composer,
    this.field, {
    super.key,
    required this.label,
    required this.focus,
    required this.next,
    required this.onPaste,
  });

  final Composer composer;
  final Field field;
  final String label;
  final FocusNode focus;

  /// Where Return goes from a title.
  final FocusNode next;

  /// Attaches the picture or file that was copied.
  final VoidCallback onPaste;

  @override
  State<ComposeField> createState() => _ComposeFieldState();
}

class _ComposeFieldState extends State<ComposeField> {
  late final _words = TextEditingController(text: _composer.text(widget.field))..addListener(_edited);
  late int _moves = _composer.moves;

  /// The words come from the composer now, not from the owner.
  var _isFollowing = false;

  Composer get _composer => widget.composer;

  /// A prompt is written in one field, everything else has a title and its details.
  bool get _isPrompt => _composer.thing == NewThing.prompt;
  bool get _isTitle => !_isPrompt && widget.field == Field.words;

  @override
  void initState() {
    super.initState();
    _composer.addListener(_follow);
    widget.focus.addListener(_focused);
  }

  @override
  void dispose() {
    _composer.removeListener(_follow);
    widget.focus.removeListener(_focused);
    _words.dispose();
    super.dispose();
  }

  void _edited() {
    if (_isFollowing) return;
    _composer.type(_words.text, widget.field);
    if (widget.focus.hasFocus) _composer.moved(_range, widget.field);
  }

  void _focused() {
    setState(() {});
    if (widget.focus.hasFocus) _composer.lookAtCopied().ignore();
    if (widget.focus.hasFocus) _composer.moved(_range, widget.field);
  }

  /// Pressed beside its words: it goes on after them.
  void _enter() {
    if (widget.focus.hasFocus) return;
    _words.selection = TextSelection.collapsed(offset: _words.text.length);
    widget.focus.requestFocus();
  }

  TextRange? get _range => switch (_words.selection) {
    final range when range.isValid => TextRange(start: range.start, end: range.end),
    _ => null,
  };

  void _follow() {
    final text = _composer.text(widget.field), hasMoved = _moves != _composer.moves;
    _moves = _composer.moves;
    final cursor = _composer.field == widget.field ? _composer.cursor?.start : null;
    if (text == _words.text && (!hasMoved || cursor == null)) return;
    _isFollowing = true;
    _words.value = TextEditingValue(
      text: text,
      selection: TextSelection.collapsed(offset: (cursor ?? text.length).clamp(0, text.length)),
    );
    _isFollowing = false;
  }

  bool get _canPaste => _composer.copied != null && _composer.canAttach && !_composer.isSending;

  /// iOS's own menu, with a line for a picture or file that was copied: a field takes only words by itself.
  Widget _menu(BuildContext context, EditableTextState field) {
    final paste = _composer.copied == Copied.picture ? 'Paste picture' : 'Paste file';
    if (SystemContextMenu.isSupportedByField(field)) {
      return SystemContextMenu.editableText(
        editableTextState: field,
        items: [
          ...SystemContextMenu.getDefaultItems(field),
          if (_canPaste) IOSSystemContextMenuItemCustom(title: paste, onPressed: widget.onPaste),
        ],
      );
    }
    return AdaptiveTextSelectionToolbar.buttonItems(
      anchors: field.contextMenuAnchors,
      buttonItems: [
        ...field.contextMenuButtonItems,
        if (_canPaste)
          ContextMenuButtonItem(
            label: paste,
            onPressed: () {
              field.hideToolbar();
              widget.onPaste();
            },
          ),
      ],
    );
  }

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
    final isBig = widget.field == Field.words;
    final type = isBig ? TypeStyle.title : TypeStyle.body, scaler = type.scaler(context);
    final style = type.on(palette.text).copyWith(fontWeight: isBig ? FontWeight.w500 : null);
    final isHearing = _composer.isListening && _composer.field == widget.field;
    final ring = isHearing
        ? palette.working.color
        : widget.focus.hasFocus
        ? palette.primary
        : null;
    final label = isHearing
        ? palette.working.color
        : widget.focus.hasFocus
        ? palette.link
        : palette.faint;
    final missing = isBig && _composer.isMissing
        ? _isPrompt
              ? 'Say or write what you want first.'
              : 'Give it a title first.'
        : null;
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true,
      onTap: _enter,
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.item),
        // Always there: the field would be made anew, and lose the keyboard, if this came and went.
        foregroundDecoration: BoxDecoration(
          borderRadius: BorderRadius.circular(Corner.control),
          border: ring == null ? null : Border.all(color: ring, width: 2),
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: Space.inside,
          children: [
            ExcludeSemantics(
              child: Wrap(
                alignment: WrapAlignment.spaceBetween,
                spacing: Space.item,
                children: [
                  Words(widget.label, TypeStyle.metaStrong, color: label),
                  if (isHearing)
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: Space.inside,
                      children: [
                        GlyphIcon(Glyph.mic, size: 16, color: label),
                        Words('Listening', TypeStyle.metaStrong, color: label),
                      ],
                    ),
                ],
              ),
            ),
            Semantics(
              identifier: '${_composer.thing.name}-${widget.field.name}',
              label: widget.label,
              container: true,
              child: MediaQuery(
                data: MediaQuery.of(context).copyWith(textScaler: scaler),
                child: Actions(
                  actions: {PasteTextIntent: _PasteAny(() => _canPaste ? widget.onPaste : null)},
                  child: TextField(
                    controller: _words,
                    focusNode: widget.focus,
                    minLines: _isTitle || room.isShort ? 1 : 3,
                    maxLines: null,
                    keyboardType: _isTitle ? TextInputType.text : TextInputType.multiline,
                    textInputAction: _isTitle ? TextInputAction.next : TextInputAction.newline,
                    onEditingComplete: _isTitle ? widget.next.requestFocus : null,
                    inputFormatters: [if (_isTitle) const _OneLine()],
                    textCapitalization: TextCapitalization.sentences,
                    cursorColor: palette.link,
                    scrollPadding: const EdgeInsets.symmetric(vertical: Space.section),
                    style: style,
                    decoration: null,
                    contextMenuBuilder: _menu,
                  ),
                ),
              ),
            ),
            if (missing != null)
              Semantics(
                identifier: 'trouble',
                container: true,
                liveRegion: true,
                child: Words(missing, TypeStyle.metaStrong, color: palette.failed.color),
              ),
          ],
        ),
      ),
    );
  }
}

/// Paste from a keyboard: words go in the field as usual, and a picture or file is attached.
class _PasteAny extends Action<PasteTextIntent> {
  _PasteAny(this.attach);

  final VoidCallback? Function() attach;

  @override
  Object? invoke(PasteTextIntent intent) {
    if (attach() case final attach?) {
      attach();
      return null;
    }
    return callingAction?.invoke(intent);
  }
}

/// A title wraps but stays one line: pasted lines are joined.
class _OneLine extends TextInputFormatter {
  const _OneLine();

  static final _breaks = RegExp(r'\s*[\r\n]+\s*');

  @override
  TextEditingValue formatEditUpdate(TextEditingValue old, TextEditingValue now) {
    if (!now.text.contains(_breaks)) return now;
    final place = now.selection.isValid ? now.selection.end : now.text.length;
    final before = now.text.substring(0, place).replaceAll(_breaks, ' ');
    return TextEditingValue(
      text: '$before${now.text.substring(place).replaceAll(_breaks, ' ')}',
      selection: TextSelection.collapsed(offset: before.length),
    );
  }
}

/// How loud it's been, newest at the right.
class VoiceBars extends StatelessWidget {
  const VoiceBars(this.levels, {super.key});

  final List<double> levels;

  @override
  Widget build(BuildContext context) {
    final color = Palette.of(context).working.color, isStill = Motion.isStill(context);
    return Semantics(
      identifier: 'listening',
      label: 'Listening',
      liveRegion: true,
      container: true,
      child: SizedBox(
        height: 56,
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.end,
          spacing: 3,
          children: [
            for (final level in levels)
              Expanded(
                child: AnimatedContainer(
                  duration: Motion.press.duration,
                  height: isStill ? 12 : 4 + level * 48,
                  decoration: BoxDecoration(color: color, borderRadius: BorderRadius.circular(2)),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
