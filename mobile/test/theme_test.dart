import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/theme/glyph.dart';
import 'package:taskboard_phone/theme/palette.dart';

/// The colours are written out in Dart. The design's own file says what they are.
void main() {
  final tokens = jsonDecode(File('../design/phone/theme.tokens.json').readAsStringSync()) as Map<String, Object?>;

  Object? at(String path) => path.split('.').fold<Object?>(tokens, (inside, key) => (inside as Map?)?[key]);

  Color primitive(Object? reference) {
    final path = (reference! as String).replaceAll(RegExp('[{}]'), '');
    final hex = ((at(path)! as Map)[r'$value'] as Map)['hex'] as String;
    return Color(0xff000000 | int.parse(hex.substring(1), radix: 16));
  }

  Color light(String name) => primitive((at('semantic.color.$name')! as Map)[r'$value']);
  Color dark(String name) =>
      primitive((((at('semantic.color.$name')! as Map)[r'$extensions'] as Map)['ultrahand'] as Map)['dark']);

  for (final (name, palette, token) in [('light', Palette.light, light), ('dark', Palette.dark, dark)]) {
    test('the $name colours are the design’s', () {
      final colors = {
        'surface': palette.surface,
        'surface-raised': palette.raised,
        'surface-sunken': palette.sunken,
        'on-surface': palette.text,
        'on-surface-body': palette.prose,
        'on-surface-variant': palette.faint,
        'outline': palette.outline,
        'divider': palette.divider,
        'primary': palette.primary,
        'primary-pressed': palette.primaryPressed,
        'on-primary': Palette.onPrimary,
        'link': palette.link,
        'on-status': palette.onStatus,
        'media': Palette.media,
        'on-media': Palette.onMedia,
        for (final tone in [Tone.needs, Tone.working, Tone.done, Tone.failed, Tone.goal, Tone.release])
          if (palette.shades(tone) case final shades) ...{
            tone.name: shades.color,
            '${tone.name}-container': shades.tint,
            'on-${tone.name}-container': shades.onTint,
          },
        'idle-container': palette.shades(Tone.idle).tint,
        'on-idle-container': palette.shades(Tone.idle).onTint,
      };
      for (final MapEntry(key: name, value: color) in colors.entries) {
        expect(color, token(name), reason: name);
      }
    });
  }

  testWidgets('every icon can be drawn', (tester) async {
    await tester.pumpWidget(
      Directionality(
        textDirection: TextDirection.ltr,
        child: Wrap(children: [for (final glyph in Glyph.values) GlyphIcon(glyph)]),
      ),
    );
    expect(tester.takeException(), isNull);
  });
}
