import 'dart:ui';

/// Reads the outline of an SVG path with the commands the icons use: M, L, H, V, C, S, A and Z.
Path svgPath(String outline) {
  final path = Path(), reader = _Reader(outline);
  var at = Offset.zero, start = Offset.zero, turn = Offset.zero;
  var command = '';
  while (!reader.isAtEnd) {
    final next = reader.command();
    if (next != null) command = next;
    final isRelative = command == command.toLowerCase(), from = isRelative ? at : Offset.zero;
    Offset point() => from + Offset(reader.number(), reader.number());
    Offset? curve;
    switch (command.toUpperCase()) {
      case 'M':
        at = start = point();
        path.moveTo(at.dx, at.dy);
        command = isRelative ? 'l' : 'L';
      case 'L':
        at = point();
        path.lineTo(at.dx, at.dy);
      case 'H':
        at = Offset(from.dx + reader.number(), at.dy);
        path.lineTo(at.dx, at.dy);
      case 'V':
        at = Offset(at.dx, from.dy + reader.number());
        path.lineTo(at.dx, at.dy);
      case 'C' || 'S':
        final first = command.toUpperCase() == 'C' ? point() : at * 2 - turn;
        final second = curve = point();
        at = point();
        path.cubicTo(first.dx, first.dy, second.dx, second.dy, at.dx, at.dy);
      case 'A':
        final radius = Radius.elliptical(reader.number(), reader.number()), rotation = reader.number();
        final isLarge = reader.flag(), isClockwise = reader.flag();
        at = point();
        path.arcToPoint(at, radius: radius, rotation: rotation, largeArc: isLarge, clockwise: isClockwise);
      case 'Z':
        path.close();
        at = start;
      default:
        throw FormatException('No such command', outline, reader.at);
    }
    turn = curve ?? at;
  }
  return path;
}

class _Reader {
  _Reader(this.text);

  static final _gap = RegExp(r'[\s,]*');
  static final _number = RegExp(r'[+-]?(\d+\.?\d*|\.\d+)');
  static final _command = RegExp('[A-Za-z]');

  final String text;
  var at = 0;

  bool get isAtEnd {
    at = _gap.matchAsPrefix(text, at)!.end;
    return at >= text.length;
  }

  String? command() => _take(_command);

  double number() => double.parse(_take(_number) ?? (throw FormatException('No number', text, at)));

  /// A single digit, which the next number may follow at once.
  bool flag() => _take(RegExp('[01]')) == '1';

  String? _take(RegExp what) {
    if (isAtEnd) return null;
    final match = what.matchAsPrefix(text, at);
    if (match != null) at = match.end;
    return match?.group(0);
  }
}
