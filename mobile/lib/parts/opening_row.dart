import 'package:flutter/widgets.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/said.dart';
import '../theme/type_style.dart';
import 'press.dart';

/// A line that opens to more about it, where it is.
class OpeningRow extends StatefulWidget {
  const OpeningRow(this.title, {super.key, required this.id, this.lead, this.value, required this.more});

  final String title;
  final String id;
  /// Before the title, which then stands clear of it.
  final Widget? lead;

  /// What `lead` shows, in a word.
  final String? value;

  /// Null when there's no more to say, and then it doesn't open.
  final WidgetBuilder? more;

  @override
  State<OpeningRow> createState() => _OpeningRowState();
}

class _OpeningRowState extends State<OpeningRow> {
  var _isOpen = false;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), more = widget.more;
    final line = Container(
      constraints: const BoxConstraints(minHeight: Measure.hit),
      padding: const EdgeInsets.symmetric(vertical: Space.related),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: Space.item,
        children: [
          if (widget.lead case final lead?)
            SizedBox(
              width: Measure.icon,
              height: TypeStyle.body.lineHeight(context),
              child: Center(child: lead),
            ),
          Expanded(child: Said(widget.title, TypeStyle.body, color: palette.text)),
          if (more != null)
            SizedBox(
              height: TypeStyle.body.lineHeight(context),
              child: AnimatedRotation(
                turns: _isOpen ? .5 : 0,
                duration: Motion.isStill(context) ? Duration.zero : Motion.press.duration,
                child: Center(widthFactor: 1, child: GlyphIcon(Glyph.down, size: 16, color: palette.faint)),
              ),
            ),
        ],
      ),
    );
    if (more == null) return Semantics(identifier: widget.id, value: widget.value, container: true, child: line);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Press(
          id: widget.id,
          label: Said.plain(widget.title),
          value: [?widget.value, _isOpen ? 'open' : 'closed'].join(', '),
          onTap: () => setState(() => _isOpen = !_isOpen),
          builder: (_, _) => line,
        ),
        AnimatedSize(
          duration: Motion.move.on(context).duration,
          curve: Motion.move.curve,
          alignment: Alignment.topLeft,
          child: _isOpen
              ? Padding(
                  padding: EdgeInsets.only(left: widget.lead == null ? 0 : Measure.icon + Space.item, bottom: Space.item),
                  child: Semantics(identifier: '${widget.id}-more', container: true, child: more(context)),
                )
              : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }
}
