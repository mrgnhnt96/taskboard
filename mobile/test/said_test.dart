import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp;
import 'package:taskboard_phone/frame/refs.dart';
import 'package:taskboard_phone/theme/ref_links.dart';
import 'package:taskboard_phone/theme/said.dart';
import 'package:taskboard_phone/theme/type_style.dart';

import 'app.dart';

void main() {
  /// The pieces that don't look or act like the text around them.
  List<String> marked(String text) => [
    for (final piece in Said.spanOf(text, TypeStyle.body).children!.cast<TextSpan>())
      if ([
            if (piece.style?.fontWeight == FontWeight.w700) 'bold',
            if (piece.style?.fontStyle == FontStyle.italic) 'italic',
            if (piece.style?.fontFamily == TypeStyle.code.family) 'code',
            if (piece is WebSpan) piece.url,
          ]
          case final looks when looks.isNotEmpty)
        '${piece.text}: ${looks.join(' ')}',
  ];

  test('marks are read', () {
    const text = '**Phone check hasn’t been run yet**, so I ran `tb  run`, *twice*. See [the `docs`](https://example.com/a_(b)).';
    expect(Said.plain(text), 'Phone check hasn’t been run yet, so I ran tb  run, twice. See the docs.');
    expect(marked(text), [
      'Phone check hasn’t been run yet: bold',
      'tb  run: code',
      'twice: italic',
      'the : https://example.com/a_(b)',
      'docs: code https://example.com/a_(b)',
    ]);
    expect(marked('**ran `it` now**'), ['ran : bold', 'it: code', ' now: bold']);
  });

  test('bullets and headings lose their marks, and lines stay as they are', () {
    expect(Said.plain('## Done\n- one\n  * two\n+ three\n\n1. four\n#5 - six'), 'Done\n• one\n  • two\n• three\n\n1. four\n#5 - six');
  });

  test('a block of code stays as it was typed', () {
    const text = 'Before\n```diff\n# not a heading\n- **a**\n```\nafter';
    expect(Said.plain(text), 'Before\n# not a heading\n- **a**\nafter');
    expect(marked(text), ['# not a heading\n- **a**: code']);
  });

  test('only web pages are links', () {
    expect(marked('[a](src/main.rs) [b](javascript:x) [c](http://c.d)'), ['c: http://c.d']);
    expect(marked('At https://a.b/c?d=1. Or (<https://e.f>)'), [
      'https://a.b/c?d=1: https://a.b/c?d=1',
      'https://e.f: https://e.f',
    ]);
  });

  test('the first paragraph ends at the first empty line', () {
    String first(String text) => Said.firstOf(text, TypeStyle.body).toPlainText();
    expect(first('One **bold** line\nand two\n\nMore'), 'One bold line\nand two');
    expect(first('**all\n\nof it**'), first('**all\n\nof it**').trimRight());
    expect(first('[a page](https://a.b)\n \nMore'), 'a page');
    expect(first('\n\nLate start\n\nMore').trim(), 'Late start');
    expect(first('Only one'), 'Only one');
  });

  test('what only looks like a mark stays', () {
    for (final text in [
      'src/**/*.rs and lib/**/*.dart',
      '*.rs, *.md and a*',
      'some_snake_case and __init__.py',
      '2 * 3 * 4 ** 5',
      'cut in the **middle of',
      'an open ` tick',
      '[task-board:T12] [x] list[0](1',
      '--- or -5',
    ]) {
      expect(Said.plain(text), text);
      expect(marked(text), isEmpty, reason: text);
    }
    expect(Said.plain(r'\*as typed\*'), '*as typed*');
  });

  testWidgets('numbers and web pages are both links, and VoiceOver reads the words alone', (tester) async {
    final opened = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: RefLinks(
            open: opened.add,
            child: const Said('**T12** is in [pull request T4](https://example.com/T5), `G3`', TypeStyle.body),
          ),
        ),
      ),
    );
    final words = find.textContaining('is in', findRichText: true);
    for (final one in ['T12', 'request', 'G3']) {
      await tester.tapWords(words, one);
    }
    expect(opened, ['T12', 'https://example.com/T5', 'G3']);
    final semantics = tester.ensureSemantics();
    await tester.pump();
    expect(tester.getSemantics(find.byType(LinkedText)).label, 'T12 is in pull request T4, G3');
    semantics.dispose();
  });

  testWidgets('a web page opens outside the app', (tester) async {
    final asked = <Object?>[];
    const channel = MethodChannel('com.mrgnhnt.taskboard/phone');
    tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (call) async {
      asked.add((call.method, call.arguments));
      return null;
    });
    addTearDown(() => tester.binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, null));
    await tester.pumpWidget(
      const MaterialApp(
        home: Center(child: RefsOn('mac', child: Said('See [this page](https://example.com)', TypeStyle.body))),
      ),
    );
    await tester.tapWords(find.textContaining('See', findRichText: true), 'page');
    expect(asked, [('open', 'https://example.com')]);
  });
}
