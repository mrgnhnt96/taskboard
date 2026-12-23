import 'package:flutter/widgets.dart';

import 'ref_links.dart';
import 'type_style.dart';

/// What an agent wrote, with its Markdown shown as it was meant: bold, code, bullets, headings and web links. Its lines
/// stay as they are.
class Said extends StatelessWidget {
  const Said(this.text, this.type, {super.key, this.color, this.maxLines, this.isFirstOnly = false});

  final String text;
  final TypeStyle type;
  final Color? color;
  final int? maxLines;

  /// Shows its first paragraph.
  final bool isFirstOnly;

  @override
  Widget build(BuildContext context) =>
      Words.rich(isFirstOnly ? firstOf(text, type) : spanOf(text, type), type, color: color, maxLines: maxLines);

  /// Without its marks, for VoiceOver.
  static String plain(String text) => spanOf(text, TypeStyle.body).toPlainText();

  static TextSpan spanOf(String text, TypeStyle type) => TextSpan(children: _read(text, type, const TextStyle(), null));

  /// The text up to its first empty line. The marks are read first, as code can have an empty line in it.
  static TextSpan firstOf(String text, TypeStyle type) {
    final whole = spanOf(text, type);
    var left = whole.toPlainText().indexOf(_emptyLine);
    if (left < 0) return whole;
    final pieces = <TextSpan>[];
    for (final piece in whole.children!.cast<TextSpan>()) {
      if (left <= 0) break;
      final all = piece.text!, words = all.length > left ? all.substring(0, left) : all;
      left -= words.length;
      pieces.add(
        piece is WebSpan
            ? WebSpan(piece.url, text: words, style: piece.style)
            : TextSpan(text: words, style: piece.style),
      );
    }
    return TextSpan(children: pieces);
  }

  static List<TextSpan> _read(String text, TypeStyle type, TextStyle look, String? link) {
    final pieces = <TextSpan>[];
    void add(String text, [TextStyle? own, String? opens]) {
      if (text.isEmpty) return;
      final style = own ?? look, url = opens ?? link;
      pieces.add(url == null ? TextSpan(text: text, style: style) : WebSpan(url, text: text, style: style));
    }

    // Letters of the code font are wider, so they're a size smaller, as in TypeStyle.code beside TypeStyle.body.
    final code = look.copyWith(
      fontFamily: TypeStyle.code.family,
      fontSize: type.size - TypeStyle.body.size + TypeStyle.code.size,
      fontWeight: TypeStyle.code.weight,
    );
    var from = 0;
    for (final mark in _marks.allMatches(text)) {
      add(text.substring(from, mark.start));
      from = mark.end;
      String? named(String name) => mark.namedGroup(name);
      if (named('block') ?? named('code') case final words?) {
        add(words, code);
      } else if (named('bold') case final words?) {
        pieces.addAll(_read(words, type, look.copyWith(fontWeight: FontWeight.w700), link));
      } else if (named('star') ?? named('line') case final words?) {
        pieces.addAll(_read(words, type, look.copyWith(fontStyle: FontStyle.italic), link));
      } else if (named('words') case final words?) {
        // Only what a browser can open.
        final to = named('to')!;
        pieces.addAll(_read(words, type, look, _web.hasMatch(to) ? to : link));
      } else if (named('angled') ?? named('bare') case final url?) {
        add(url, null, link ?? url);
      } else if (named('indent') case final indent?) {
        add('$indent• ');
      } else if (named('escaped') case final letter?) {
        add(letter);
      }
    }
    add(text.substring(from));
    return pieces;
  }

  static final _emptyLine = RegExp(r'(?<=\S)[ \t]*\n[ \t]*\n');
  static final _web = RegExp('^https?://', caseSensitive: false);

  /// Stricter than Markdown where agents write about code: `src/**/*.rs`, `snake_case` and `__init__` stay as typed.
  static final _marks = RegExp(
    [
      r'^[ \t]*```[^\n`]*\n(?<block>[^]*?)\n[ \t]*```[ \t]*$',
      r'(?<!`)(?<ticks>`+)(?!`) ?(?<code>(?:[^\n]|\n(?!\n))+?) ?(?<!`)\k<ticks>(?!`)',
      r'\\(?<escaped>[\\`*_\[\]#])',
      r'^(?<indent>[ \t]*)[*+-][ \t]+(?=\S)',
      r'^#{1,6}[ \t]+(?=\S)',
      r'!?\[(?<words>(?:[^\[\]\n]|\[[^\[\]\n]*\])+)\]\((?<to>(?:[^\s()]|\([^\s()]*\))+)(?:[ \t]+"[^"\n]*")?\)',
      r'<(?<angled>https?://[^\s<>]+)>',
      r'(?<bare>https?://[^\s<>`"]*[^\s<>`"*_.,;:!?()\[\]' "'" r'’”])',
      r'(?<![\w*/])\*\*(?![\s*])(?<bold>(?:[^\n]|\n(?!\n))+?)(?<!\s)\*\*(?![\w/])',
      r'(?<![\w*/])\*(?![\s*./])(?<star>(?:[^*\n]|\*\*|\n(?!\n))+?)(?<![\s*/])\*(?![\w*/])',
      r'(?<![\w/])_(?![\s_])(?<line>(?:[^_\n]|(?<=\w)_(?=\w)|\n(?!\n))+?)(?<![\s_])_(?![\w/])',
    ].join('|'),
    multiLine: true,
  );
}
