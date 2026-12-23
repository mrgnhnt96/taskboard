import 'package:material_ui/material_ui.dart';

import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';

/// Where the owner types.
class WordField extends StatelessWidget {
  const WordField({
    super.key,
    required this.id,
    required this.label,
    required this.words,
    this.hint,
    this.focus,
    this.onDone,
    this.lines = 1,
    this.action,
    this.isPlain = false,
  });

  final String id;

  /// What VoiceOver calls it.
  final String label;
  final TextEditingController words;
  final String? hint;
  final FocusNode? focus;
  final ValueChanged<String>? onDone;

  /// How many lines it grows to.
  final int lines;
  final TextInputAction? action;

  /// It takes the words as they're typed: a link, or a name.
  final bool isPlain;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    OutlineInputBorder border(Color color, double width) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(Corner.control),
      borderSide: BorderSide(color: color, width: width),
    );
    return Semantics(
      identifier: id,
      label: label,
      container: true,
      child: TextField(
        controller: words,
        focusNode: focus,
        minLines: 1,
        maxLines: lines,
        textInputAction: action,
        autocorrect: !isPlain,
        enableSuggestions: !isPlain,
        textCapitalization: isPlain ? TextCapitalization.none : TextCapitalization.sentences,
        onSubmitted: onDone,
        cursorColor: palette.primary,
        style: TypeStyle.body.on(palette.text),
        decoration: InputDecoration(
          hintText: hint,
          hintStyle: TypeStyle.body.on(palette.faint),
          filled: true,
          fillColor: palette.raised,
          hoverColor: Colors.transparent,
          constraints: const BoxConstraints(minHeight: Measure.button),
          contentPadding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.item),
          enabledBorder: border(palette.outline, 1),
          focusedBorder: border(palette.primary, 2),
        ),
      ),
    );
  }
}
