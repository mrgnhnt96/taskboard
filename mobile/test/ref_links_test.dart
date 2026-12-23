import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart' show MaterialApp, SelectionArea;
import 'package:taskboard_phone/parts/press.dart';
import 'package:taskboard_phone/theme/ref_links.dart';
import 'package:taskboard_phone/theme/type_style.dart';

import 'app.dart';

void main() {
  List<String> refsIn(String text, {String? own}) => [
    for (final place in RefLinks(open: (_) {}, own: own, child: const SizedBox()).placesIn(TextSpan(text: text))) place.opens,
  ];

  test('numbers of tasks, goals and backlog items are links', () {
    expect(refsIn('T12 waits for H4 (G3), then T5/T6 and T7-T9. See B70.'), ['T12', 'H4', 'G3', 'T5', 'T6', 'T7', 'T9', 'B70']);
    expect(refsIn('[task-board:T12] T8’s'), ['T12', 'T8']);
  });

  test('what only looks like one is not', () {
    expect(refsIn('t12 UTF8 AT4 T4x T0 fix-T12 T4-beta B2.1 T_4 PR #12 v1.2'), isEmpty);
    expect(refsIn('T12 and T13', own: 'T12'), ['T13']);
  });

  Future<List<String>> show(WidgetTester tester, Widget Function(Widget words) around) async {
    final opened = <String>[];
    await tester.pumpWidget(
      MaterialApp(
        home: Center(
          child: RefLinks(open: opened.add, child: around(const Words('After T12 and G3 are both done', TypeStyle.body))),
        ),
      ),
    );
    return opened;
  }

  final words = find.textContaining('After', findRichText: true);

  testWidgets('a tap opens the one under it, also where text can be selected', (tester) async {
    for (final around in [(Widget words) => words, (Widget words) => SelectionArea(child: words)]) {
      final opened = await show(tester, around);
      await tester.tapWords(words, 'G3');
      await tester.tapWords(words, 'T12');
      await tester.tapWords(words, 'both done');
      expect(opened, ['G3', 'T12']);
    }
  });

  testWidgets('a button with a number in it does its own thing', (tester) async {
    var presses = 0;
    final opened = await show(tester, (words) => Press(id: 'it', onTap: () => presses++, builder: (_, _) => words));
    await tester.tapWords(words, 'T12');
    expect(opened, isEmpty);
    expect(presses, 1);
  });

  testWidgets('VoiceOver reads it as one text, with an action for each', (tester) async {
    final semantics = tester.ensureSemantics();
    final opened = await show(tester, (words) => words);
    final node = tester.getSemantics(find.byType(LinkedText));
    expect(node.label, 'After T12 and G3 are both done');
    final id = CustomSemanticsAction.getIdentifier(const CustomSemanticsAction(label: 'Open G3'));
    node.owner!.performAction(node.id, SemanticsAction.customAction, id);
    expect(opened, ['G3']);
    semantics.dispose();
  });
}
