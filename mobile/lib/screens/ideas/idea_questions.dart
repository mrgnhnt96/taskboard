import 'package:flutter/widgets.dart';

import '../../ideas/idea.dart';
import '../../models/later.dart';
import '../../parts/rising.dart';
import '../../parts/word_field.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../needs/bits.dart';

/// What the owner has answered, and the next question.
class IdeaQuestions extends StatelessWidget {
  const IdeaQuestions(
    this.desk, {
    super.key,
    required this.answered,
    required this.question,
    required this.isOff,
    required this.onTyping,
  });

  final IdeaDesk desk;
  final List<({String question, String answer})> answered;
  final QuestionBlock? question;
  final bool isOff;
  final ValueChanged<bool> onTyping;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.item,
      children: [
        for (final (place, one) in answered.indexed)
          Semantics(
            identifier: 'answered-${place + 1}',
            container: true,
            child: MergeSemantics(
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: Space.related),
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: Space.item,
                  children: [
                    GlyphIcon(Glyph.tick, color: palette.done.color, line: TypeStyle.meta),
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Said(one.question, TypeStyle.meta, color: palette.faint),
                          Said(one.answer, TypeStyle.strong, color: palette.text),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
        if (question case final question?)
          Rising(
            key: ValueKey(question.id),
            child: _Open(desk, question, isOff: isOff, onTyping: onTyping),
          ),
      ],
    );
  }
}

class _Open extends StatefulWidget {
  const _Open(this.desk, this.question, {required this.isOff, required this.onTyping});

  final IdeaDesk desk;
  final QuestionBlock question;
  final bool isOff;
  final ValueChanged<bool> onTyping;

  @override
  State<_Open> createState() => _OpenState();
}

class _OpenState extends State<_Open> {
  late final _words = TextEditingController(text: widget.desk.own);

  @override
  void initState() {
    super.initState();
    _words.addListener(_write);
  }

  void _write() {
    // The next question may be here already, before this one has left.
    if (widget.desk.question?.id == widget.question.id) widget.desk.own = _words.text;
  }

  @override
  void dispose() {
    _words.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final _Open(:desk, :question, :isOff) = widget;
    final palette = Palette.of(context), hasChoices = question.choices.isNotEmpty;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.item,
      children: [
        Semantics(
          identifier: 'question',
          header: true,
          container: true,
          child: Said(question.text, TypeStyle.bold, color: palette.text),
        ),
        if (hasChoices)
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            spacing: Space.related,
            children: [
              for (final (place, choice) in question.choices.indexed)
                AnswerRow(
                  choice,
                  id: 'choice-${place + 1}',
                  isChosen: desk.choice == choice,
                  // A second tap takes it back, so the owner's own words can go alone.
                  onTap: isOff ? null : () => desk.choice = desk.choice == choice ? '' : choice,
                ),
            ],
          ),
        Focus(
          canRequestFocus: false,
          skipTraversal: true,
          onFocusChange: widget.onTyping,
          child: WordField(
            id: 'own-words',
            label: hasChoices ? 'Your own words' : 'Your answer',
            words: _words,
            lines: 6,
            showsLabel: true,
            error: desk.isMissing ? (hasChoices ? 'Choose or write an answer first' : 'Write an answer first') : null,
          ),
        ),
      ],
    );
  }
}
