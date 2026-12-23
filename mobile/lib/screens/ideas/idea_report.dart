import 'package:flutter/widgets.dart';

import '../../frame/page_frame.dart';
import '../../models/later.dart';
import '../../parts/opening_row.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../needs/long_text.dart';

/// What the report comes to, and its few facts.
class Verdict extends StatelessWidget {
  const Verdict({super.key, required this.gist, required this.facts});

  final String? gist;
  final List<(Glyph?, String)> facts;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: Space.item,
      children: [
        if (gist case final gist?) Said(gist, TypeStyle.said, color: palette.text),
        if (facts.isNotEmpty)
          Semantics(
            identifier: 'facts',
            container: true,
            child: MergeSemantics(
              child: Wrap(
                spacing: Space.gutter,
                runSpacing: Space.inside,
                children: [
                  for (final (glyph, words) in facts)
                    Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: Space.inside,
                      children: [
                        if (glyph != null) GlyphIcon(glyph, size: 20, color: palette.text),
                        Flexible(child: Words(words, TypeStyle.metaStrong, color: palette.text)),
                      ],
                    ),
                ],
              ),
            ),
          ),
      ],
    );
  }
}

class WaysSection extends StatelessWidget {
  const WaysSection(this.block, {super.key});

  final CompareBlock block;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isLarge = Room.of(context).isLargeText;
    final suggested = Row(
      mainAxisSize: MainAxisSize.min,
      spacing: Space.inside,
      children: [
        GlyphIcon(Glyph.tick, size: 16, color: palette.faint, line: TypeStyle.strong),
        Flexible(child: Words('Suggested', TypeStyle.metaStrong, color: palette.faint)),
      ],
    );
    return PageSection(
      id: 'ways',
      title: 'Ways to do it',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.gutter,
        children: [
          for (final Choice(:name, :pros, :cons) in block.options)
            MergeSemantics(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: Space.inside,
                children: [
                  if (isLarge) ...[
                    Said(name, TypeStyle.strong, color: palette.text),
                    if (name == block.lean) suggested,
                  ] else
                    Row(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      spacing: Space.item,
                      children: [
                        Expanded(child: Said(name, TypeStyle.strong, color: palette.text)),
                        if (name == block.lean) suggested,
                      ],
                    ),
                  for (final pro in pros) _Side(Glyph.plus, 'For', pro),
                  for (final con in cons) _Side(Glyph.minus, 'Against', con),
                ],
              ),
            ),
        ],
      ),
    );
  }
}

class _Side extends StatelessWidget {
  const _Side(this.glyph, this.says, this.words);

  final Glyph glyph;
  final String says;
  final String words;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Semantics(
      label: '$says: ${Said.plain(words)}',
      excludeSemantics: true,
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: Space.related,
        children: [
          SizedBox(
            width: Measure.icon,
            child: Center(child: GlyphIcon(glyph, size: 20, color: palette.prose, line: TypeStyle.meta)),
          ),
          Expanded(child: Said(words, TypeStyle.meta, color: palette.prose)),
        ],
      ),
    );
  }
}

/// The steps it would take, on a line from one to the next.
class FlowSection extends StatelessWidget {
  const FlowSection(this.block, {super.key});

  final FlowBlock block;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), height = TypeStyle.body.lineHeight(context);
    return PageSection(
      id: 'flow',
      title: 'How it would work',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          for (final (place, FlowStep(:name, :isNew)) in block.steps.indexed) ...[
            if (place > 0)
              Container(
                width: 2,
                height: Space.gutter,
                margin: const EdgeInsets.only(left: Measure.icon / 2 - 1),
                color: palette.divider,
              ),
            MergeSemantics(
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: Space.item,
                children: [
                  SizedBox(
                    width: Measure.icon,
                    height: height,
                    child: Center(
                      child: isNew
                          ? GlyphIcon(Glyph.add, color: palette.text)
                          : DecoratedBox(
                              decoration: BoxDecoration(color: palette.outline, shape: BoxShape.circle),
                              child: const SizedBox.square(dimension: 8),
                            ),
                    ),
                  ),
                  Expanded(
                    child: Wrap(
                      spacing: Space.related,
                      crossAxisAlignment: WrapCrossAlignment.center,
                      children: [
                        Prose(name),
                        if (isNew) Words('New', TypeStyle.metaStrong, color: palette.faint),
                      ],
                    ),
                  ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }
}

/// What to watch out for, or what it could grow into: short lines, those with more to say open.
class PointsSection extends StatelessWidget {
  const PointsSection(this.block, {super.key, required this.id});

  final PointsBlock block;
  final String id;

  @override
  Widget build(BuildContext context) {
    final title = block.title?.trim() ?? '';
    return PageSection(
      id: id,
      title: title.isEmpty ? 'Watch out' : title,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          for (final (place, Point(:short, :detail)) in block.items.indexed)
            OpeningRow(
              short,
              id: '$id-${place + 1}',
              more: switch (detail?.trim() ?? '') {
                '' => null,
                final detail => (context) => Said(detail, TypeStyle.meta, color: Palette.of(context).faint),
              },
            ),
        ],
      ),
    );
  }
}

class CodeSection extends StatelessWidget {
  const CodeSection(this.block, {super.key});

  final CodeBlock block;

  @override
  Widget build(BuildContext context) => PageSection(
    id: 'code',
    title: 'Code it touches',
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.item,
      children: [
        for (final CodePlace(:what, :file) in block.items)
          MergeSemantics(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Prose(what),
                Words(file, TypeStyle.ref, color: Palette.of(context).faint),
              ],
            ),
          ),
      ],
    ),
  );
}
