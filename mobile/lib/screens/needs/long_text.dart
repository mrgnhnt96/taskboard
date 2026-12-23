import 'package:flutter/widgets.dart';

import '../../api/mac_error.dart';
import '../../api/read.dart';
import '../../needs/doing.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Text to read in full.
class Prose extends StatelessWidget {
  const Prose(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) => Words(text, TypeStyle.body, color: Palette.of(context).prose);
}

/// Text its Mac may have cut short. The rest is read when it's asked for.
class LongText extends StatefulWidget {
  const LongText(this.matter, {super.key, required this.field, required this.text}) : isOutput = false;

  /// What a command printed.
  LongText.output(this.matter, {super.key}) : field = 'text', text = matter.item.text, isOutput = true;

  final Matter matter;

  /// Its name in the item.
  final String field;
  final String text;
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

  @override
  void didUpdateWidget(LongText old) {
    super.didUpdateWidget(old);
    if (old.text == widget.text && old.matter == widget.matter) return;
    _more = '';
    _next = null;
    _hasRead = false;
    _trouble = null;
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
          Prose(text),
        if (isCut) LinkWords('Read the rest', id: 'read-${widget.field}', onTap: _isReading ? null : _read),
        if (_trouble case final trouble?) Words(trouble, TypeStyle.meta, color: palette.shades(Tone.failed).color),
      ],
    );
  }
}
