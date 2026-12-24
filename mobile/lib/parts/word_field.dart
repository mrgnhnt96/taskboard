import 'package:material_ui/material_ui.dart';

import '../theme/glyph.dart';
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
    this.keepsKeyboard = false,
    this.glyph,
    this.trailing,
    this.error,
    this.showsLabel = false,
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

  /// Return doesn't close the keyboard.
  final bool keepsKeyboard;
  final Glyph? glyph;

  /// At its end, as Clear is.
  final Widget? trailing;

  /// What's wrong with the words, under them.
  final String? error;

  /// The label is above it too.
  final bool showsLabel;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    OutlineInputBorder border(Color color, double width) => OutlineInputBorder(
      borderRadius: BorderRadius.circular(Corner.control),
      borderSide: BorderSide(color: color, width: width),
    );
    final field = Semantics(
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
        onEditingComplete: keepsKeyboard ? words.clearComposing : null,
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
          prefixIcon: glyph == null ? null : Center(widthFactor: 1, child: GlyphIcon(glyph!, size: 20, color: palette.faint)),
          prefixIconConstraints: const BoxConstraints(minWidth: Measure.hit, minHeight: Measure.hit),
          suffixIcon: trailing,
          enabledBorder: error == null ? border(palette.outline, 1) : border(palette.failed.color, 2),
          focusedBorder: border(error == null ? palette.primary : palette.failed.color, 2),
        ),
      ),
    );
    if (!showsLabel && error == null) return field;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.related,
      children: [
        if (showsLabel) ExcludeSemantics(child: Words(label, TypeStyle.label, color: palette.prose)),
        field,
        if (error case final error?)
          Semantics(
            identifier: '$id-error',
            container: true,
            liveRegion: true,
            child: Words(error, TypeStyle.meta, color: palette.failed.color),
          ),
      ],
    );
  }
}
