import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../models/needs.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/word_field.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import 'bits.dart';
import 'reply_files.dart';

/// The answers to pick from and the owner's own words, for each question.
class QuestionParts extends StatelessWidget {
  const QuestionParts(this.matter, {super.key, required this.words, required this.sendsBeside});

  final Matter matter;

  /// For the first question's field.
  final FocusNode words;
  final bool sendsBeside;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), questions = matter.questions, isMany = questions.length > 1;
    final parts = Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: isMany ? Space.section : Space.related,
      children: [
        for (final (place, question) in (questions.isEmpty ? const <Question?>[null] : questions).indexed)
          Semantics(
            identifier: isMany ? 'question-${place + 1}' : null,
            container: isMany,
            explicitChildNodes: isMany,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              spacing: Space.related,
              children: [
                if (question != null && isMany)
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      if (question.header case final header? when !header.isBlank)
                        Words(header, TypeStyle.label, color: palette.faint),
                      Semantics(
                        header: true,
                        child: Said(question.question, TypeStyle.bold, color: palette.text),
                      ),
                    ],
                  ),
                for (final (at, option) in (question?.options ?? const <Option>[]).indexed)
                  AnswerRow(
                    option.label,
                    id: 'answer-${at + 1}',
                    about: option.description,
                    isChosen: matter.isPicked(at, question: place),
                    onTap: matter.deed.doing != null ? null : () => matter.choose(at, question: place),
                  ),
                if (matter.takesWords) _field(place, question, isMany: isMany),
              ],
            ),
          ),
        if (ReplyFiles.isIn(matter)) ReplyFiles(matter),
      ],
    );
    // What was typed now wouldn't go along.
    final isGoing = matter.isUploading;
    return ExcludeFocus(
      excluding: isGoing,
      child: IgnorePointer(ignoring: isGoing, child: parts),
    );
  }

  Widget _field(int place, Question? question, {required bool isMany}) {
    final field = _OwnWords(
      matter,
      place: place,
      label: question == null || question.options.isEmpty ? 'Your answer' : 'Your own words',
      focus: place == 0 ? words : null,
    );
    if (!sendsBeside || isMany && !matter.isReady) return field;
    return Row(
      crossAxisAlignment: CrossAxisAlignment.end,
      spacing: Space.related,
      children: [
        Expanded(child: field),
        SizedBox(
          width: 128,
          child: Pill(
            'Send now',
            id: 'send',
            look: PillLook.main,
            onTap: matter.isOff || !matter.isReady ? null : matter.send,
          ),
        ),
      ],
    );
  }
}

/// Keeps the field and the draft the same, whichever of them changes.
class _OwnWords extends StatefulWidget {
  const _OwnWords(this.matter, {required this.place, required this.label, this.focus});

  final Matter matter;
  final int place;
  final String label;
  final FocusNode? focus;

  @override
  State<_OwnWords> createState() => _OwnWordsState();
}

class _OwnWordsState extends State<_OwnWords> {
  late final _words = TextEditingController(text: _drafted);

  String get _drafted => widget.matter.draft.words[widget.place] ?? '';

  @override
  void initState() {
    super.initState();
    _words.addListener(_typed);
    widget.matter.addListener(_changed);
  }

  @override
  void dispose() {
    widget.matter.removeListener(_changed);
    _words.dispose();
    super.dispose();
  }

  void _typed() {
    if (_words.text != _drafted) widget.matter.write(_words.text, question: widget.place);
  }

  void _changed() {
    if (_words.text != _drafted) _words.text = _drafted;
  }

  @override
  Widget build(BuildContext context) => WordField(
    id: 'words',
    label: widget.label,
    hint: widget.label,
    words: _words,
    focus: widget.focus,
    lines: 8,
    action: TextInputAction.newline,
  );
}
