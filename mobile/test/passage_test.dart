import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/screens/needs/passage.dart';

void main() {
  test('a short text stays as it is', () {
    final [only] = paragraphsOf('The page is built. It needs one link so people find it.');
    expect(only.isList, isFalse);
    expect(only.says, ['The page is built. It needs one link so people find it.']);
  });

  test('a long paragraph is a point for each thing it says, and loses no words', () {
    const text =
        'Build 5 (0.1.0) is VALID on TestFlight: 4 was refused for missing contacts/calendar purpose strings, added in '
        'Info.plist on this branch; package and no-port checks passed (both; twice). Simulator paired with both throwaway '
        'boards; new task sent from the app, e.g. The first one.';
    final [done, next] = paragraphsOf('$text\n\nNext: check the lent iPhone.');
    expect(done.isList, isTrue);
    expect(done.says, [
      'Build 5 (0.1.0) is VALID on TestFlight: 4 was refused for missing contacts/calendar purpose strings, added in '
          'Info.plist on this branch; package and no-port checks passed (both; twice).',
      'Simulator paired with both throwaway boards; new task sent from the app, e.g. The first one.',
    ]);
    expect(done.says.join(' '), text);
    expect((next.title, next.says.single, next.isList), ('Next', 'Check the lent iPhone.', false));
  });

  test('a very long sentence is split at its semicolons, and code is left whole', () {
    final long = 'Word ${'word ' * 45}';
    final [only] = paragraphsOf('It ran `a; b` first; ${long.trim()}; then it stopped.');
    expect(only.says, ['It ran `a; b` first', long.trim(), 'then it stopped.']);
  });

  test('lines written as a list are one list', () {
    final [before, list] = paragraphsOf('Two things:\n- one\n- two');
    expect(before.says, ['Two things:']);
    expect(list.says, ['one', 'two']);
    expect(list.isList, isTrue);
  });

  test('bold and links are never cut in two, and a mark that’s never closed cuts nothing', () {
    final long = 'Word ${'word ' * 45}';
    final [bold] = paragraphsOf('**It is done. All of it.** See [Page one. Two](https://a.b). ${long.trim()}');
    expect(bold.says, ['**It is done. All of it.** See [Page one. Two](https://a.b).', long.trim()]);
    final [open] = paragraphsOf('It is ** open. ${long.trim()}. Then it stopped.');
    expect(open.says, ['It is ** open.', '${long.trim()}.', 'Then it stopped.']);
  });

  test('a block of code is one thing', () {
    final [before, code, after] = paragraphsOf('Ran:\n```sh\n- a\n\nb\n```\nDone');
    expect(before.says, ['Ran:']);
    expect((code.says.single, code.isList), ('```sh\n- a\n\nb\n```', false));
    expect(after.says, ['Done']);
  });
}
