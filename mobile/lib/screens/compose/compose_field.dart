import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../compose/composer.dart';
import '../../frame/new_menu.dart';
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
  });

  final Composer composer;
  final Field field;
  final String label;
  final FocusNode focus;

  /// Where Return goes from a title.
  final FocusNode next;

  @override
  State<ComposeField> createState() => _ComposeFieldState();
}

class _ComposeFieldState extends State<ComposeField> {
  late final _words = TextEditingController(text: _composer.text(widget.field))..addListener(_edited);
  late int _moves = _composer.moves;

  /// The words come from the composer now, not from the owner.
  var _isFollowing = false;

  Composer get _composer => widget.composer;

  /// A goal is written in one field, everything else has a title and its details.
  bool get _isGoal => _composer.thing == NewThing.goal;
  bool get _isTitle => !_isGoal && widget.field == Field.words;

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
    if (widget.focus.hasFocus) _composer.moved(_range, widget.field);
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

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
    final isBig = widget.field == Field.words;
    final type = isBig ? TypeStyle.title : TypeStyle.body, scaler = type.scaler(context);
    final style = type.on(palette.text).copyWith(fontWeight: isBig ? FontWeight.w500 : null);
    final isHearing = _composer.isListening && _composer.field == widget.field;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        ExcludeSemantics(child: Words(widget.label, TypeStyle.metaStrong, color: palette.text)),
        Padding(
          padding: const EdgeInsets.symmetric(vertical: Space.related),
          child: Semantics(
            identifier: '${_composer.thing.name}-${widget.field.name}',
            label: widget.label,
            container: true,
            child: MediaQuery(
              data: MediaQuery.of(context).copyWith(textScaler: scaler),
              child: TextField(
                controller: _words,
                focusNode: widget.focus,
                minLines: _isTitle || room.isShort ? 1 : _isGoal ? 3 : 2,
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
              ),
            ),
          ),
        ),
        if (!_isGoal) FieldRule(isOn: widget.focus.hasFocus, isHearing: isHearing),
      ],
    );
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

/// The line under what's written, in the colour of who's writing.
class FieldRule extends StatelessWidget {
  const FieldRule({super.key, required this.isOn, this.isHearing = false});

  final bool isOn;

  /// Dictation puts its words here.
  final bool isHearing;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    // Always as high as the thicker one, so nothing moves when it's focused.
    return SizedBox(
      height: 2,
      child: Align(
        alignment: Alignment.topCenter,
        child: Container(
          height: isOn || isHearing ? 2 : 1,
          color: isHearing
              ? palette.working.color
              : isOn
              ? palette.link
              : palette.outline,
        ),
      ),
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
