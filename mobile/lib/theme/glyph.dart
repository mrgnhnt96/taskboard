import 'package:flutter/widgets.dart';

import 'metrics.dart';
import 'svg_path.dart';
import 'type_style.dart';

/// The icons, as outlines on a 24 by 24 grid.
enum Glyph {
  question('M4 5h16v11H11l-4 4v-4H4zM10 9a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6.9M12 13.6v.1'),
  stop('M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16v.1'),
  closed('M3 5h18v14H3zM7 9l3 3-3 3M14 9.5l4 5M18 9.5l-4 5'),
  flag('M6 21V4h12l-3 4 3 4H6'),
  design('M4 4h16v16H4zM4 9h16M10 9v11'),
  todo('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 12.2l2.4 2.4 4.6-5'),
  clock('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2'),
  task('M5 5h14v14H5zM9 12h6'),
  backlog('M5 6h14M5 12h14M5 18h8'),
  wait('M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM5 20c.8-3.4 3.5-5 7-5s6.2 1.6 7 5'),
  shield('M12 3l8 3v6c0 4.5-3.2 7.6-8 9-4.8-1.4-8-4.5-8-9V6z'),
  work('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 8.5l5.5 3.5-5.5 3.5z'),
  pause('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 9v6M14 9v6'),
  ring('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z'),
  hour('M7 3h10M7 21h10M8 3c0 5 8 6 8 9s-8 4-8 9M16 3c0 5-8 6-8 9s8 4 8 9'),
  pr('M7 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7 8v12M17 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17 16V9a3 3 0 0 0-3-3h-3'),
  doc('M6 3h8l4 4v14H6zM9 11h6M9 15h6'),
  warn('M12 4l9 16H3zM12 10v4.5M12 17v.1'),
  bug('M8 9h8v6a4 4 0 0 1-8 0zM9.5 9a2.5 2.5 0 0 1 5 0M4 8l4 2M20 8l-4 2M3.5 13.5H8M16 13.5h4.5M5 19l3.5-2M19 19l-3.5-2'),
  gap('M4 6h6v12H4M20 6h-6v12h6'),
  follow('M5 5v7a3 3 0 0 0 3 3h11M15 11l4 4-4 4'),
  clean('M14 4l-3 8M8 12h7l2 8H5zM10 16v4M13.5 16v4'),
  needs('M4 5h16v14H4zM4 13h5l1.5 2.5h3L15 13h5'),
  prompt('M4 5h16v14H4zM8 10l2.5 2.5L8 15M13 15h3.5'),
  goals('M3 17h4M10 17h4M10 13h4M17 17h4'),
  ideas('M9 18h6M10 21h4M12 3a6 6 0 0 0-3.6 10.8c.6.5.9 1.2.9 2h5.4c0-.8.3-1.5.9-2A6 6 0 0 0 12 3z'),
  releases('M4 4h8l8 8-8 8-8-8zM8 8v.1'),
  mac('M5 5h14v10H5zM2.5 19h19'),
  phone('M7 3h10v18H7zM11 18h2'),
  wifi('M3 9.5c5-4.6 13-4.6 18 0M6.5 13c3-2.8 8-2.8 11 0M10 16.5c1.2-1 2.8-1 4 0M12 19.5v.01'),
  away('M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M3 12h18M12 3c3.5 3 3.5 15 0 18M12 3c-3.5 3-3.5 15 0 18'),
  off('M4 4l16 16M8.5 15.5a5 5 0 0 1 5-1.3M5 12a10 10 0 0 1 5-2.7M14 9.2A10 10 0 0 1 19 12M12 19v.1'),
  face('M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 9.5v1M15 9.5v1M12 9.5v3h-1M9.3 15.2c1.6 1.2 3.8 1.2 5.4 0'),
  back('M15 5l-7 7 7 7'),
  go('M9 5l7 7-7 7'),
  down('M6 9l6 6 6-6'),
  plus('M12 5v14M5 12h14'),
  more('M5.5 12h.1M12 12h.1M18.5 12h.1'),
  tick('M5 12.5l4.5 4.5L19 7.5'),
  no('M6 6l12 12M18 6L6 18'),
  gauge('M4 18a9 9 0 1 1 16 0M12 14l4-5'),
  leaves('M9 5H5v14h14v-4M13 5h6v6M19 5l-9 9'),
  again('M20 12a8 8 0 1 1-2.5-5.8M20 4v4h-4'),
  mic('M12 3a3 3 0 0 0-3 3v6a3 3 0 0 0 6 0V6a3 3 0 0 0-3-3zM5.5 11.5a6.5 6.5 0 0 0 13 0M12 18v3'),
  folder('M3 6h6.5l2 2.5H21V19H3z'),
  search('M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.2 16.2L21 21'),
  bin('M5 7h14M10 4h4M7 7l1 13h8l1-13'),
  add('M5 5h14v14H5zM12 8.5v7M8.5 12h7'),
  minus('M6 12h12'),
  remove('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8 12h8'),
  pencil('M4 20l1-4.5L16.5 4 20 7.5 8.5 19z'),
  clip(
    'M19.5 11.5l-7.6 7.6a4.7 4.7 0 0 1-6.7-6.7l8-8a3.2 3.2 0 0 1 4.5 4.5l-7.9 7.9a1.6 1.6 0 0 1-2.3-2.3l7.2-7.2',
  ),
  camera('M4 7h4l1.5-2.5h5L16 7h4v12H4zM12 9.5a3.3 3.3 0 1 0 0 6.6 3.3 3.3 0 0 0 0-6.6z'),
  photos('M4 5h16v14H4zM4 16l4.5-4.5 4 4 3-3L20 17M15.5 8.8v.1'),
  smile('M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 10v.1M15 10v.1M8.5 14.5c2 2 5 2 7 0'),
  file('M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6'),
  paste('M8 5H5v16h14V5h-3M9 3h6v4H9z');

  const Glyph(this._outline);

  final String _outline;
  static final _paths = <Glyph, Path>{};

  Path get path => _paths[this] ??= svgPath(_outline);

  /// The dots of [more] are only as large as the pen.
  double get _pen => this == more ? 3 : 2;
}

/// An icon in the colour of the text around it. VoiceOver skips it: the word beside it says the same.
class GlyphIcon extends StatelessWidget {
  const GlyphIcon(this.glyph, {super.key, this.size = Measure.icon, this.color, this.line});

  final Glyph glyph;
  final double size;
  final Color? color;

  /// The words beside it, which may run over several lines: it stands level with the first.
  final TypeStyle? line;

  @override
  Widget build(BuildContext context) {
    final color = this.color ?? DefaultTextStyle.of(context).style.color ?? const Color(0xff000000);
    final icon = CustomPaint(size: Size.square(size), painter: _GlyphPainter(glyph, color));
    final height = line?.lineHeight(context) ?? 0;
    return height <= size ? icon : SizedBox(width: size, height: height, child: Center(child: icon));
  }
}

class _GlyphPainter extends CustomPainter {
  const _GlyphPainter(this.glyph, this.color);

  final Glyph glyph;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    canvas
      ..scale(size.width / 24)
      ..drawPath(
        glyph.path,
        Paint()
          ..color = color
          ..style = PaintingStyle.stroke
          ..strokeWidth = glyph._pen
          ..strokeCap = StrokeCap.round
          ..strokeJoin = StrokeJoin.round,
      );
  }

  @override
  bool shouldRepaint(_GlyphPainter old) => old.glyph != glyph || old.color != color;
}
