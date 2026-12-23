import 'package:flutter/widgets.dart';

import '../../api/mac_error.dart';
import '../../api/read.dart';
import '../../parts/buttons.dart';
import '../../store/mac_store.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';

/// Text that shows the first lines of its first paragraph until the rest is asked for, which may still be on its Mac.
class FoldedText extends StatefulWidget {
  const FoldedText(this.text, {super.key, required this.mac, required this.of, required this.field, this.isCut = false});

  final String text;
  final MacStore mac;

  /// The goal, task or item it belongs to, and its name in there.
  final String of;
  final String field;

  /// Its Mac sent only the start of it.
  final bool isCut;

  @override
  State<FoldedText> createState() => _FoldedTextState();
}

class _FoldedTextState extends State<FoldedText> {
  static const _short = 260, _lines = 5;

  var _isOpen = false;
  var _isReading = false;
  var _hasFailed = false;
  var _more = '';

  /// Where to read on. Null before the first read and after the last.
  int? _next;
  var _hasAll = false;

  bool get _isMissing => widget.isCut && !_hasAll;

  @override
  void didUpdateWidget(FoldedText old) {
    super.didUpdateWidget(old);
    if (old.text == widget.text && old.of == widget.of) return;
    _more = '';
    _next = null;
    _hasAll = false;
    _hasFailed = false;
    // What was open stays open.
    if (_isOpen && _isMissing && !_isReading) _read();
  }

  Future<void> _read() async {
    setState(() {
      _isOpen = true;
      _isReading = _isMissing;
      _hasFailed = false;
    });
    if (!_isMissing) return;
    final text = widget.text;
    try {
      do {
        // Counted in characters as the Mac counts them, which isn't how Dart does.
        final from = _next ?? text.runes.length;
        final more = await widget.mac.read(Read.text(of: widget.of, field: widget.field, from: from));
        if (!mounted || widget.text != text) return;
        setState(() {
          _more += more.text;
          _next = more.next;
          _hasAll = more.next == null;
        });
      } while (!_hasAll);
    } on MacError {
      _hasFailed = true;
    } finally {
      if (mounted) {
        setState(() => _isReading = false);
        if (widget.text != text) _read().ignore();
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final text = widget.text + _more;
    final isFolded = !_isOpen && (_isMissing || text.length > _short);
    final link = switch (this) {
      _ when _hasFailed => 'Not all read. Try again',
      _ when _isReading => 'Reading…',
      _ when isFolded || _isMissing => 'Read the rest',
      _ => null,
    };
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Said(text, TypeStyle.body, color: Palette.of(context).prose, maxLines: isFolded ? _lines : null, isFirstOnly: isFolded),
        if (link != null)
          LinkWords(link, id: 'read-${widget.field}', isFlush: true, onTap: _isReading ? null : () => _read().ignore()),
      ],
    );
  }
}

/// What was said, or what was printed as it was printed.
class SunkenText extends StatelessWidget {
  const SunkenText(this.text, {super.key, this.isCode = false});

  final String text;
  final bool isCode;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(Space.item),
      decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(Corner.media)),
      child: isCode ? Words(text, TypeStyle.code, color: palette.text) : Said(text, TypeStyle.meta, color: palette.text),
    );
  }
}
