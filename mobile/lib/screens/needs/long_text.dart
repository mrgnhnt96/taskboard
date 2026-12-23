import 'package:flutter/widgets.dart';

import '../../api/mac_error.dart';
import '../../api/read.dart';
import '../../needs/doing.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'passage.dart';

export 'passage.dart';

/// Text its Mac may have cut short. The rest is read when it's asked for.
class LongText extends StatefulWidget {
  const LongText(this.matter, {super.key, required this.field, required this.text})
    : gist = const [],
      isOutput = false;

  /// With what it comes down to first, when it's very long.
  LongText.background(this.matter, {super.key, required this.text})
    : field = 'background',
      gist = matter.item.gist,
      isOutput = false;

  /// What a command printed.
  LongText.output(this.matter, {super.key}) 
    : field = 'text',
      text = matter.item.text,
      gist = const [],
      isOutput = true;

  final Matter matter;

  /// Its name in the item.
  final String field;
  final String text;
  final List<String> gist;
  final bool isOutput;

  @override
  State<LongText> createState() => _LongTextState();
}

class _LongTextState extends State<LongText> {
  var _more = '';
  int? _next;
  var _hasRead = false;
  var _isReading = false;
  String? _trouble;

  /// The one there was when the page opened: a later one would move what's being read.
  late var _gist = widget.gist;
  var _isOpen = false;

  @override
  void didUpdateWidget(LongText old) {
    super.didUpdateWidget(old);
    if (old.text == widget.text && old.matter == widget.matter) return;
    _more = '';
    _next = null;
    _hasRead = false;
    _trouble = null;
    _gist = widget.gist;
    _isOpen = false;
  }

  Future<void> _read() async {
    final LongText(:matter, :field, :text) = widget;
    setState(() => _isReading = true);
    try {
      // Counted in characters as the Mac counts them, which isn't how Dart does.
      final more = await matter.mac.read(Read.text(of: matter.key, field: field, from: _next ?? text.runes.length));
      if (!mounted || widget.text != text) return;
      _more += more.text;
      _next = more.next;
      _hasRead = true;
      _trouble = null;
    } on MacError catch (error) {
      _trouble = error.why(matter.mac);
    } finally {
      if (mounted) setState(() => _isReading = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), text = widget.text + _more;
    final isCut = widget.matter.item.cut.contains(widget.field) && (!_hasRead || _next != null);
    if (_gist.isNotEmpty && !_isOpen) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Points(_gist),
          LinkWords('Read it all', id: 'open-${widget.field}', isFlush: true, onTap: () => setState(() => _isOpen = true)),
        ],
      );
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (widget.isOutput)
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(Space.item),
            decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(Corner.media)),
            child: Words(text, TypeStyle.code, color: palette.text),
          )
        else
          Passage(text),
        if (isCut) LinkWords('Read the rest', id: 'read-${widget.field}', onTap: _isReading ? null : _read),
        if (_trouble case final trouble?) Words(trouble, TypeStyle.meta, color: palette.shades(Tone.failed).color),
        if (_gist.isNotEmpty)
          LinkWords('Show less', id: 'close-${widget.field}', isFlush: true, onTap: () => setState(() => _isOpen = false)),
      ],
    );
  }
}
