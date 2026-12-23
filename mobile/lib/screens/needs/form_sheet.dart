import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../parts/word_field.dart';
import '../../theme/metrics.dart';

/// A sheet that asks for a few words. What was typed is kept when it's closed.
class FormSheet extends StatefulWidget {
  const FormSheet(
    this.title, {
    super.key,
    required this.id,
    required this.label,
    required this.words,
    required this.missing,
    required this.verb,
    required this.onTyped,
    required this.onSave,
    this.lines = 1,
    this.back,
    this.more = const [],
  });

  final String title;
  final String id;
  final String label;
  final String words;

  /// What it says when there are none.
  final String missing;
  final String verb;
  final ValueChanged<String> onTyped;
  final Future<void> Function() onSave;
  final int lines;
  final VoidCallback? back;

  /// Between the field and the button.
  final List<Widget> more;

  @override
  State<FormSheet> createState() => _FormSheetState();
}

class _FormSheetState extends State<FormSheet> {
  late final _words = TextEditingController(text: widget.words)..addListener(_typed);
  final _focus = FocusNode();
  late var _typedLast = widget.words;
  var _isMissing = false;

  @override
  void initState() {
    super.initState();
    // Once the sheet is there, so the keyboard doesn't push it while it comes up.
    WidgetsBinding.instance.addPostFrameCallback((_) => _focus.requestFocus());
  }

  @override
  void dispose() {
    _words.dispose();
    _focus.dispose();
    super.dispose();
  }

  void _typed() {
    if (_words.text == _typedLast) return;
    _typedLast = _words.text;
    widget.onTyped(_words.text);
    if (_isMissing) setState(() => _isMissing = false);
  }

  void _save() {
    if (_words.text.isBlank) {
      setState(() => _isMissing = true);
      _focus.requestFocus();
      return;
    }
    Navigator.pop(context);
    widget.onSave().ignore();
  }

  @override
  Widget build(BuildContext context) => SheetFrame(
    widget.title,
    id: widget.id,
    back: widget.back,
    children: [
      Padding(
        padding: Sides.of(context) + const EdgeInsets.only(top: Space.related),
        child: WordField(
          id: 'words',
          label: widget.label,
          showsLabel: true,
          words: _words,
          focus: _focus,
          lines: widget.lines,
          action: widget.lines > 1 ? TextInputAction.newline : TextInputAction.done,
          error: _isMissing ? widget.missing : null,
        ),
      ),
      ...widget.more,
      Padding(
        padding: Sides.of(context) + const EdgeInsets.only(top: Space.group),
        child: ButtonRow([Pill(widget.verb, id: 'save', look: PillLook.main, onTap: _save)]),
      ),
    ],
  );
}
