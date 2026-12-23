import 'package:flutter/widgets.dart';

import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';

/// Text to read in full.
class Prose extends StatelessWidget {
  const Prose(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) => Said(text, TypeStyle.body, color: Palette.of(context).prose);
}

/// Text to read in full, however an agent wrote it: a paragraph too long to take in is a point for each thing it says.
class Passage extends StatelessWidget {
  const Passage(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: Space.item,
    children: [
      for (final paragraph in paragraphsOf(text))
        Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          spacing: Space.inside,
          children: [
            if (paragraph.title case final title?) Words(title, TypeStyle.bold, color: Palette.of(context).text),
            paragraph.isList ? Points(paragraph.says) : Prose(paragraph.says.single),
          ],
        ),
    ],
  );
}

class Points extends StatelessWidget {
  const Points(this.points, {super.key});

  final List<String> points;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    spacing: Space.related,
    children: [
      for (final point in points)
        MergeSemantics(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: Space.related,
            children: [
              ExcludeSemantics(child: Words('•', TypeStyle.body, color: Palette.of(context).faint)),
              Expanded(child: Prose(point)),
            ],
          ),
        ),
    ],
  );
}

typedef Paragraph = ({String? title, List<String> says, bool isList});

/// More characters than this is more than about five lines on a phone.
const _long = 200;
final _bullet = RegExp(r'^\s*[-*+•]\s+');
final _fence = RegExp(r'^\s*```');
final _next = RegExp(r'^Next:\s+(?=\S)');

List<Paragraph> paragraphsOf(String text) {
  final paragraphs = <Paragraph>[];
  var wasBullet = false;
  final lines = text.split('\n');
  for (var at = 0; at < lines.length; at++) {
    final line = lines[at];
    // A block of code is one thing, with its lines as they are.
    if (_fence.hasMatch(line)) {
      final end = lines.indexWhere(_fence.hasMatch, at + 1);
      if (end > 0) {
        paragraphs.add((title: null, says: [lines.sublist(at, end + 1).join('\n')], isList: false));
        wasBullet = false;
        at = end;
        continue;
      }
    }
    if (line.trim().isEmpty) {
      wasBullet = false;
      continue;
    }
    if (_bullet.hasMatch(line)) {
      final point = line.replaceFirst(_bullet, '').trim();
      wasBullet ? paragraphs.last.says.add(point) : paragraphs.add((title: null, says: [point], isList: true));
      wasBullet = true;
      continue;
    }
    wasBullet = false;
    final isNext = _next.hasMatch(line), rest = line.replaceFirst(_next, '').trim();
    final said = isNext ? rest.replaceRange(0, 1, rest[0].toUpperCase()) : rest;
    final says = said.length > _long ? _thingsIn(said) : [said];
    paragraphs.add((title: isNext ? 'Next' : null, says: says, isList: says.length > 1));
  }
  return paragraphs;
}

/// Its sentences, and the parts of a long one that has semicolons.
List<String> _thingsIn(String text) => [
  for (final sentence in _split(text, _endsSentence))
    if (sentence.length > _long)
      for (final part in _split(sentence, (text, at) => text[at] == ';'))
        part.endsWith(';') ? part.substring(0, part.length - 1) : part
    else
      sentence,
];

const _short = {'e.g.', 'i.e.', 'vs.', 'etc.', 'no.', 'approx.'};
final _starts = RegExp(r'[\p{Lu}\p{N}“"‘`(]', unicode: true);

bool _endsSentence(String text, int at) {
  if (!'.!?'.contains(text[at]) || at + 2 >= text.length || !_starts.hasMatch(text[at + 2])) return false;
  return !_short.contains(text.substring(text.lastIndexOf(' ', at) + 1, at + 1).toLowerCase());
}

/// Cut after each character that ends a part and has a space after it, but never inside brackets, code or bold.
List<String> _split(String text, bool Function(String text, int at) ends) {
  final parts = <String>[];
  var from = 0, depth = 0, isCode = false, isBold = false;
  for (var at = 0; at < text.length - 1; at++) {
    switch (text[at]) {
      case '`':
        isCode = !isCode;
      case '*' when !isCode && text[at + 1] == '*':
        // One that's never closed isn't bold.
        isBold = !isBold && text.contains('**', at + 2);
        at++;
        continue;
      case '(' || '[' when !isCode:
        depth++;
      case ')' || ']' when !isCode && depth > 0:
        depth--;
    }
    if (isCode || isBold || depth > 0 || text[at + 1] != ' ' || !ends(text, at)) continue;
    parts.add(text.substring(from, at + 1).trim());
    from = at + 1;
  }
  return [...parts, text.substring(from).trim()];
}
