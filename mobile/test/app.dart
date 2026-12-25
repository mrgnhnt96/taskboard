import 'package:flutter/rendering.dart';
import 'package:flutter/widgets.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:taskboard_phone/stand_in/launch.dart';
import 'package:taskboard_phone/start/app.dart';
import 'package:taskboard_phone/start/opened.dart';

import 'support.dart';

/// The whole app in a widget test, on stand-in Macs.
extension App on WidgetTester {
  void goTo(List<AppLifecycleState> states) => states.forEach(binding.handleAppLifecycleStateChanged);

  Future<Opened> open(
    Set<String> words, {
    Size size = const Size(393, 852),
    double text = 1,
    bool isStill = false,
  }) async {
    view
      ..physicalSize = size * 3
      ..devicePixelRatio = 3;
    platformDispatcher
      ..textScaleFactorTestValue = text
      ..accessibilityFeaturesTestValue = FakeAccessibilityFeatures(reduceMotion: isStill, disableAnimations: isStill);
    addTearDown(view.reset);
    addTearDown(platformDispatcher.clearAllTestValues);
    final opened = await standIn(words, fixtures);
    goTo([AppLifecycleState.resumed]);
    await pumpWidget(PhoneApp(open: () async => opened));
    addTearDown(opened.macs.background);
    return opened;
  }

  /// Lets time pass until it's true.
  Future<void> until(bool Function() happened, [String what = 'it']) async {
    for (var i = 0; i < 100 && !happened(); i++) {
      await pump(const Duration(milliseconds: 100));
      // A stream that's cancelled says so in the real event loop.
      await runAsync(() => Future<void>.delayed(Duration.zero));
    }
    expect(happened(), isTrue, reason: '$what never happened. On screen: ${[for (final text in widgetList<RichText>(find.byType(RichText).hitTestable())) text.text.toPlainText()].join(' | ')}');
  }

  Future<void> shows(String text) => until(() => find.text(text).hitTestable().evaluate().isNotEmpty, '“$text”');

  Finder id(String id) => find.bySemanticsIdentifier(id);

  Future<void> tapOn(String identifier) async {
    final there = id(identifier).hitTestable();
    await until(() => there.evaluate().isNotEmpty, identifier);
    await tap(there.first);
    await rest();
  }

  /// The one of these that's in another, as in one Mac's row.
  Finder within(String outer, String identifier) => find.descendant(of: id(outer), matching: id(identifier));

  Future<void> tapWithin(String outer, String identifier) async {
    final there = within(outer, identifier).hitTestable();
    await until(() => there.evaluate().isNotEmpty, '$identifier in $outer');
    await tap(there.first);
    await rest();
  }

  /// Taps some of the words in a text.
  Future<void> tapWords(Finder text, String words) async {
    final paragraph = renderObject<RenderParagraph>(find.descendant(of: text, matching: find.byType(RichText), matchRoot: true).first);
    final start = paragraph.text.toPlainText().indexOf(words);
    final box = paragraph.getBoxesForSelection(TextSelection(baseOffset: start, extentOffset: start + words.length)).first;
    await tapAt(paragraph.localToGlobal(box.toRect().center));
    await rest();
  }

  bool has(String identifier) => id(identifier).evaluate().isNotEmpty;

  /// Scrolls the page until it's there, clear of the bars.
  Future<void> reach(String identifier, {double by = 200}) async {
    for (var i = 0; i < 60 && !has(identifier); i++) {
      await drag(find.byType(Scrollable).hitTestable().first, Offset(0, -by), warnIfMissed: false);
      await pump(const Duration(milliseconds: 50));
      await runAsync(() => Future<void>.delayed(Duration.zero));
    }
    expect(has(identifier), isTrue, reason: '$identifier isn’t on the page');
    await Scrollable.ensureVisible(element(id(identifier).first), alignment: 0.5);
    await rest();
  }

  /// Pulls the page down to read it again.
  Future<void> pullDown() async {
    final finger = await startGesture(getCenter(find.byType(CustomScrollView).hitTestable().first));
    for (var i = 0; i < 20; i++) {
      await finger.moveBy(const Offset(0, 15));
      await pump(const Duration(milliseconds: 16));
    }
    await finger.up();
    await rest();
  }

  /// Until what moves has moved.
  Future<void> rest() async {
    for (var i = 0; i < 8; i++) {
      await pump(const Duration(milliseconds: 100));
    }
  }

  /// Closes the streams, so no timer is left.
  Future<void> close() async {
    await pumpWidget(const SizedBox());
    await pump(const Duration(minutes: 2));
  }
}
