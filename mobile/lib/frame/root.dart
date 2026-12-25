import 'dart:async';

import 'package:cupertino_ui/cupertino_ui.dart' show CupertinoRouteTransitionMixin;
import 'package:flutter/widgets.dart';

import '../connecting/connect_page.dart';
import '../parts/sheet.dart';
import '../screens/goals_tab.dart';
import '../screens/ideas_tab.dart';
import '../screens/needs_tab.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import 'dock.dart';
import 'frame.dart';
import 'macs_sheet.dart';
import 'new_menu.dart';
import 'refs.dart';

/// The app: a stack of pages in each tab, the dock over them, and connecting a Mac over everything.
class Root extends StatefulWidget {
  const Root({super.key});

  @override
  State<Root> createState() => _RootState();
}

class _RootState extends State<Root> {
  /// The tabs that were opened. The others wait until they are.
  final _seen = <FrameTab>{};
  final _new = GlobalKey();
  var _dock = 0.0;

  @override
  void initState() {
    super.initState();
    Frame.read(context)
      ..closeSheets = () {
        if (mounted) Navigator.of(context, rootNavigator: true).popUntil((route) => route.isFirst);
      }
      ..openMac = (mac) {
        if (mounted) openSheet<void>(context, (_) => MacsSheet(mac: mac), isPressed: false).ignore();
      };
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), connecting = frame.connecting;
    _seen.add(frame.tab);
    final isCovered = frame.isMenuOpen || connecting != null;
    return ColoredBox(
      color: Palette.of(context).surface,
      child: Stack(
        fit: StackFit.expand,
        children: [
          ExcludeSemantics(
            excluding: isCovered,
            child: ExcludeFocus(
              excluding: isCovered,
              child: DockRoom(
                height: _dock,
                child: Stack(
                  fit: StackFit.expand,
                  children: [
                    for (final tab in FrameTab.values)
                      if (_seen.contains(tab))
                        Offstage(
                          key: ValueKey(tab),
                          offstage: tab != frame.tab,
                          child: TickerMode(
                            enabled: tab == frame.tab && connecting == null,
                            child: ExcludeFocus(excluding: tab != frame.tab, child: _Pages(tab, frame.openIn(tab))),
                          ),
                        ),
                    IgnorePointer(
                      ignoring: !frame.showsTabs,
                      child: ExcludeSemantics(
                        excluding: !frame.showsTabs,
                        child: AnimatedOpacity(
                          opacity: frame.showsTabs ? 1 : 0,
                          duration: Motion.fade.duration,
                          child: Dock(newKey: _new, onHeight: (height) => setState(() => _dock = height)),
                        ),
                      ),
                    ),
                  ],
                ),
              ),
            ),
          ),
          ExcludeSemantics(
            excluding: connecting != null,
            child: NewMenu(frame, from: _new, make: frame.make),
          ),
          AnimatedSwitcher(
            duration: Motion.move.on(context).duration,
            switchInCurve: Motion.move.on(context).curve,
            switchOutCurve: Motion.move.on(context).curve.flipped,
            layoutBuilder: (shown, before) => Stack(fit: StackFit.expand, children: [...before, ?shown]),
            transitionBuilder: (child, animation) => Motion.isStill(context)
                ? FadeTransition(opacity: animation, child: child)
                : SlideTransition(position: animation.drive(Tween(begin: const Offset(0, 1), end: Offset.zero)), child: child),
            child: connecting == null ? null : ConnectPage(connecting, key: ObjectKey(connecting)),
          ),
        ],
      ),
    );
  }
}

/// A tab's own page, and what's open on top of it.
class _Pages extends StatelessWidget {
  const _Pages(this.tab, this.open);

  final FrameTab tab;
  final List<Open> open;

  static Widget _page(BuildContext context, Place place) => RefsOn(
    place.mac ?? _only(context),
    own: place.ref,
    child: Builder(builder: place.page),
  );

  static String? _only(BuildContext context) => switch (Frame.of(context).macs.all) {
    [final only] => only.id,
    _ => null,
  };

  @override
  Widget build(BuildContext context) => Navigator(
    pages: [
      _Page(
        key: ValueKey(tab),
        builder: (_) => switch (tab) {
          FrameTab.needs => const NeedsTab(),
          FrameTab.goals => const GoalsTab(),
          FrameTab.ideas => const IdeasTab(),
        },
      ),
      for (final one in open) _Page(key: ObjectKey(one), open: one, builder: (context) => _page(context, one.place)),
    ],
    onDidRemovePage: (page) {
      // Swiped away. One the frame closed is no longer in it.
      if ((page as _Page).open case final open?) {
        final frame = Frame.read(context);
        scheduleMicrotask(() => frame.wentAway(tab, open));
      }
    },
  );
}

class _Page extends Page<void> {
  const _Page({required super.key, required this.builder, this.open});

  final WidgetBuilder builder;
  final Open? open;

  @override
  Route<void> createRoute(BuildContext context) => _PageRoute(this);
}

/// Slides as iOS pages do, and back under a finger from the edge. With Reduce Motion it fades.
class _PageRoute extends PageRoute<void> with CupertinoRouteTransitionMixin<void> {
  _PageRoute(_Page page) : super(settings: page);

  bool get _isStill => Motion.isStill(navigator!.context);

  @override
  Widget buildContent(BuildContext context) => (settings as _Page).builder(context);

  @override
  String? get title => null;

  @override
  bool get maintainState => true;

  @override
  Duration get transitionDuration => _isStill ? Motion.fade.duration : super.transitionDuration;

  @override
  Widget buildTransitions(
    BuildContext context,
    Animation<double> animation,
    Animation<double> secondaryAnimation,
    Widget child,
  ) {
    final fades = Motion.isStill(context) && !popGestureInProgress;
    return FadeTransition(
      opacity: fades ? animation : kAlwaysCompleteAnimation,
      child: CupertinoRouteTransitionMixin.buildPageTransitions(
        this,
        context,
        fades ? kAlwaysCompleteAnimation : animation,
        fades ? kAlwaysDismissedAnimation : secondaryAnimation,
        child,
      ),
    );
  }
}
