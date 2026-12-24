import 'package:flutter/widgets.dart';

import 'ref_links.dart';

/// The sizes of text. All of them grow with the size the owner chose in Settings.
enum TypeStyle {
  headline(28, FontWeight.w700, 1.2, growth: .42),
  title(22, FontWeight.w700, 1.25, growth: .73),

  /// What somebody said, as a title.
  said(22, FontWeight.w500, 1.25, growth: .73),
  bold(17, FontWeight.w700, 1.35),
  body(17, FontWeight.w400, 1.4),
  strong(17, FontWeight.w500, 1.35),
  meta(15, FontWeight.w400, 1.4),
  metaStrong(15, FontWeight.w500, 1.4),
  metaBold(15, FontWeight.w700, 1.4),
  label(13, FontWeight.w500, 1.4),
  tab(11, FontWeight.w500, 1.2),
  tabCurrent(11, FontWeight.w700, 1.2),
  ref(13, FontWeight.w400, 1.4, family: _mono),
  code(15, FontWeight.w400, 1.4, family: _mono),

  /// As iOS writes a notification.
  notice(15, FontWeight.w400, 1.35, family: _system),
  noticeBold(15, FontWeight.w600, 1.35, family: _system);

  const TypeStyle(this.size, this.weight, this.line, {this.growth = 1, this.family = _sans});

  static const _sans = 'Atkinson Hyperlegible Next';
  static const _mono = 'JetBrains Mono';
  static const _system = 'CupertinoSystemText';

  final double size;
  final FontWeight weight;
  final double line;

  /// How much of the growth of the text around it it takes: iOS lets what's large already grow less.
  final double growth;
  final String family;

  TextStyle get style => TextStyle(
    fontFamily: family,
    fontSize: size,
    fontWeight: weight,
    height: line,
    leadingDistribution: TextLeadingDistribution.even,
    letterSpacing: 0,
    decoration: TextDecoration.none,
  );

  TextStyle on(Color color) => style.copyWith(color: color);

  /// `most` is the largest the letters may get, for bars that can't grow with them.
  TextScaler scaler(BuildContext context, {double? most}) {
    final around = MediaQuery.textScalerOf(context).scale(size) / size;
    final own = around > 1 ? 1 + (around - 1) * growth : around;
    return TextScaler.linear(most != null && size * own > most ? most / size : own);
  }

  /// The height of one line on this screen.
  double lineHeight(BuildContext context) => scaler(context).scale(size) * line;
}

/// Text in one of the [TypeStyle]s.
class Words extends StatelessWidget {
  const Words(
    this.text,
    this.type, {
    super.key,
    this.color,
    this.maxLines,
    this.align,
    this.most,
    this.isTabular = false,
  }) : span = null;

  /// Words of more than one colour.
  const Words.rich(this.span, this.type, {super.key, this.color, this.maxLines, this.align, this.most, this.isTabular = false})
    : text = '';

  final String text;
  final TextSpan? span;
  final TypeStyle type;

  /// The colour around it, when it has none of its own.
  final Color? color;
  final int? maxLines;
  final TextAlign? align;
  final double? most;

  /// Figures that change keep their place.
  final bool isTabular;

  @override
  Widget build(BuildContext context) {
    final style = type.style.copyWith(
      color: color ?? DefaultTextStyle.of(context).style.color,
      fontFeatures: isTabular ? const [FontFeature.tabularFigures()] : null,
    );
    Widget show(InlineSpan span) => Text.rich(
      span,
      style: style,
      maxLines: maxLines,
      overflow: maxLines == null ? null : TextOverflow.ellipsis,
      textAlign: align,
      textScaler: type.scaler(context, most: most),
    );
    final span = this.span ?? TextSpan(text: text), links = RefLinks.maybeOf(context);
    if (links == null || links.placesIn(span).isEmpty) return show(span);
    return LinkedText(span, links: links, builder: show);
  }
}
