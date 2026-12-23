import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../connect/pair_link.dart';
import 'opened.dart';
import 'start_page.dart';

/// Opens the Macs, and closes their streams while the app is in the background.
class PhoneApp extends StatefulWidget {
  const PhoneApp({super.key, this.open = Opened.onThisPhone});

  final Future<Opened> Function() open;

  @override
  State<PhoneApp> createState() => _PhoneAppState();
}

class _PhoneAppState extends State<PhoneApp> with WidgetsBindingObserver {
  Opened? _opened;

  /// The pairing link to follow. Only a debug build takes one from outside.
  final _link = ValueNotifier<String?>(null);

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
    _link.value ??= opened.link;
    setState(() => _opened = opened);
    if (WidgetsBinding.instance.lifecycleState == AppLifecycleState.resumed) opened.macs.foreground();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    switch (state) {
      case AppLifecycleState.resumed:
        _opened?.macs.foreground();
      case AppLifecycleState.paused:
        _opened?.macs.background();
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

  void _follow(String link) {
    if (kDebugMode && link.startsWith('${PairLink.scheme}:')) _link.value = link;
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _opened?.macs.dispose();
    _link.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    title: 'Taskboard',
    theme: _theme(Brightness.light),
    darkTheme: _theme(Brightness.dark),
    onGenerateRoute: (_) => null,
    onGenerateInitialRoutes: (_) => [
      MaterialPageRoute<void>(
        builder: (_) => _opened == null ? const Scaffold() : StartPage(_opened!, link: _link),
      ),
    ],
  );

  static ThemeData _theme(Brightness brightness) =>
      ThemeData(brightness: brightness, fontFamily: 'Atkinson Hyperlegible Next');
}
