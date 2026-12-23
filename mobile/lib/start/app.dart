import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../connect/pair_link.dart';
import '../frame/frame.dart';
import '../frame/root.dart';
import '../theme/palette.dart';
import 'opened.dart';

/// Opens the Macs, and closes their streams while the app is in the background.
class PhoneApp extends StatefulWidget {
  const PhoneApp({super.key, this.open = Opened.onThisPhone});

  final Future<Opened> Function() open;

  @override
  State<PhoneApp> createState() => _PhoneAppState();
}

class _PhoneAppState extends State<PhoneApp> with WidgetsBindingObserver {
  Frame? _frame;

  /// A pairing link that came before the Macs were there.
  String? _early;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _follow(WidgetsBinding.instance.platformDispatcher.defaultRouteName);
    unawaited(_open());
  }

  Future<void> _open() async {
    final opened = await widget.open();
    if (!mounted) return opened.macs.dispose();
    final frame = Frame(opened.macs, phoneName: opened.phoneName, model: opened.model, alerts: opened.alerts);
    if (_early ?? opened.link case final link?) frame.follow(link);
    setState(() => _frame = frame);
    if (WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) opened.macs.foreground();
    unawaited(frame.notifications.check());
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        _frame?.macs.foreground();
        _frame?.notifications.check().ignore();
      case AppLifecycleState.paused:
        _frame?.macs.background();
      // The Face ID prompt and the app switcher: too short to let the streams go.
      case AppLifecycleState.inactive || AppLifecycleState.hidden || AppLifecycleState.detached:
    }
  }

  /// Links never reach the navigator, which has no pages by name.
  @override
  Future<bool> didPushRouteInformation(RouteInformation routeInformation) async {
    _follow('${routeInformation.uri}');
    return true;
  }

  /// Only a debug build takes a link from outside.
  void _follow(String link) {
    if (!kDebugMode || !link.startsWith('${PairLink.scheme}:')) return;
    _frame == null ? _early = link : _frame!.follow(link);
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    if (_frame case final frame?) {
      frame.dispose();
      frame.macs.dispose();
    }
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Taskboard',
    debugShowCheckedModeBanner: false,
    theme: _theme(Brightness.light),
    darkTheme: _theme(Brightness.dark),
    onGenerateRoute: (_) => null,
    onGenerateInitialRoutes: (_) => [MaterialPageRoute<void>(builder: (_) => const Root())],
    // Around the navigator, so that the sheets have the frame too.
    builder: (context, pages) => switch (_frame) {
      final frame? => FrameScope(frame: frame, child: pages!),
      null => ColoredBox(color: Palette.of(context).surface),
    },
  );

  static ThemeData _theme(Brightness brightness) =>
      ThemeData(brightness: brightness, fontFamily: 'Atkinson Hyperlegible Next');
}
