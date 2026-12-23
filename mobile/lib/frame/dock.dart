import 'dart:ui';

import 'package:flutter/widgets.dart';

import '../parts/measured.dart';
import '../parts/press.dart';
import '../parts/rising.dart';
import '../parts/undo_bar.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'frame.dart';

/// How much of the bottom of a page the dock covers. The list under it ends that much later.
class DockRoom extends InheritedWidget {
  const DockRoom({super.key, required this.height, required super.child});

  final double height;

  static double of(BuildContext context) => context.dependOnInheritedWidgetOfExactType<DockRoom>()?.height ?? 0;

  @override
  bool updateShouldNotify(DockRoom old) => old.height != height;
}

/// Something that floats over the page and lets a little of it through.
class Floating extends StatelessWidget {
  const Floating({super.key, required this.corner, required this.child, this.color});

  final double corner;

  /// Its own colour, when nothing shows through it.
  final Color? color;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), corners = BorderRadius.circular(corner);
    final shadow = BoxShadow(
      color: Palette.media.withValues(alpha: color == null ? .18 : .24),
      offset: const Offset(0, 8),
      blurRadius: 24,
    );
    if (color case final color?) {
      return DecoratedBox(
        decoration: BoxDecoration(color: color, borderRadius: corners, boxShadow: [shadow]),
        child: child,
      );
    }
    return DecoratedBox(
      decoration: BoxDecoration(borderRadius: corners, boxShadow: [shadow]),
      child: ClipRRect(
        borderRadius: corners,
        child: BackdropFilter(
          filter: ImageFilter.compose(outer: _saturated, inner: ImageFilter.blur(sigmaX: 20, sigmaY: 20)),
          child: DecoratedBox(
            decoration: BoxDecoration(
              color: palette.raised.withValues(alpha: .88),
              borderRadius: corners,
              border: Border.all(color: palette.divider),
            ),
            child: child,
          ),
        ),
      ),
    );
  }

  /// 1.6 times the colour of what's behind.
  static const _saturated = ColorFilter.matrix([
    1.4724, -.4291, -.0433, 0, 0, //
    -.1276, 1.1709, -.0433, 0, 0, //
    -.1276, -.4291, 1.5567, 0, 0, //
    0, 0, 0, 1, 0, //
  ]);
}

/// Opens Search over the page it's on. It's at the bottom right of every page.
class SearchButton extends StatelessWidget {
  const SearchButton({super.key, this.size});

  final double? size;

  @override
  Widget build(BuildContext context) {
    final size = this.size ?? roundSize(context);
    return Press(
      id: 'search',
      label: 'Search',
      scale: .94,
      corner: size / 2,
      onTap: () {
        Haptic.press.play();
        Frame.read(context).search();
      },
      builder: (_, _) => Floating(
        corner: size / 2,
        child: SizedBox.square(
          dimension: size,
          child: Center(child: GlyphIcon(Glyph.search, size: 26, color: Palette.of(context).text)),
        ),
      ),
    );
  }

  /// Smaller where there's little room.
  static double roundSize(BuildContext context) {
    final room = Room.of(context);
    return room.isShort || room.isNarrow ? Measure.button : Measure.round;
  }
}

class NewButton extends StatelessWidget {
  const NewButton({super.key, required this.isOpen});

  final bool isOpen;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), size = SearchButton.roundSize(context);
    return Press(
      id: 'new',
      label: isOpen ? 'Close' : 'New',
      scale: .94,
      corner: size / 2,
      ringColor: palette.text,
      onTap: () {
        Haptic.press.play();
        Frame.read(context).isMenuOpen = !isOpen;
      },
      builder: (_, isPressed) => Floating(
        corner: size / 2,
        color: isPressed ? palette.primaryPressed : palette.primary,
        child: SizedBox.square(
          dimension: size,
          child: Center(
            child: TweenAnimationBuilder(
              tween: Tween(end: isOpen ? 1.0 : 0.0),
              duration: Motion.isStill(context) ? Duration.zero : Motion.spring.duration,
              curve: Motion.spring.curve,
              builder: (_, turn, icon) => Transform.rotate(angle: turn * .7853981633974483, child: icon),
              child: const GlyphIcon(Glyph.plus, size: 28, color: Palette.onPrimary),
            ),
          ),
        ),
      ),
    );
  }
}

/// The tabs, Search and New, and what can be undone above them. On an iPhone on its side they stand at the right.
class Dock extends StatelessWidget {
  const Dock({super.key, required this.newKey, required this.onHeight});

  /// On New, so its menu can open from there.
  final GlobalKey newKey;
  final ValueChanged<double> onHeight;

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), room = Room.of(context), palette = Palette.of(context);
    final undos = UndoBars(frame);
    if (room.hasRail) {
      final bottom = room.edges.bottom > Space.item ? room.edges.bottom : Space.item;
      return Stack(
        children: [
          Positioned(
            left: room.left,
            right: room.right + railRoom,
            bottom: bottom,
            child: Measured(onHeight: onHeight, child: undos),
          ),
          Positioned(
            right: room.right,
            bottom: bottom,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: Space.related,
              children: [_Tabs(frame), const SearchButton(), NewButton(key: newKey, isOpen: frame.isMenuOpen)],
            ),
          ),
        ],
      );
    }
    final round = [const SearchButton(), NewButton(key: newKey, isOpen: frame.isMenuOpen)];
    return Align(
      alignment: Alignment.bottomCenter,
      heightFactor: 1,
      child: Measured(
        onHeight: onHeight,
        child: Stack(
          children: [
            Positioned.fill(
              // The rows behind it can still be pressed.
              child: IgnorePointer(
                child: DecoratedBox(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topCenter,
                      end: Alignment.bottomCenter,
                      colors: [palette.surface.withValues(alpha: 0), palette.surface],
                      stops: const [0, .78],
                    ),
                  ),
                ),
              ),
            ),
            Padding(
            padding: EdgeInsets.fromLTRB(room.left, Space.related, room.right, room.bottom),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                undos,
                if (room.isLargeText) ...[
                  Row(mainAxisAlignment: MainAxisAlignment.end, spacing: Space.related, children: round),
                  const SizedBox(height: Space.related),
                  _Tabs(frame),
                ] else
                  Row(spacing: Space.related, children: [Expanded(child: _Tabs(frame)), ...round]),
              ],
            ),
          ),
          ],
        ),
      ),
    );
  }

  /// What the tabs take from the right of a page on its side.
  static const railRoom = 84.0;
}

/// What the owner just did, one bar each, the newest at the bottom.
class UndoBars extends StatelessWidget {
  const UndoBars(this.frame, {super.key});

  final Frame frame;

  @override
  Widget build(BuildContext context) => Column(
    mainAxisSize: MainAxisSize.min,
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      for (final undo in frame.undos)
        Padding(
          key: ObjectKey(undo),
          padding: const EdgeInsets.only(bottom: Space.item),
          child: Rising(
            child: Align(
              alignment: Alignment.centerLeft,
              child: UndoBar(undo, close: () => frame.drop(undo)),
            ),
          ),
        ),
    ],
  );
}

class _Tabs extends StatelessWidget {
  const _Tabs(this.frame);

  final Frame frame;

  @override
  Widget build(BuildContext context) {
    final isRail = Room.of(context).hasRail;
    final tabs = [
      for (final tab in FrameTab.values)
        _Tab(
          tab,
          isCurrent: frame.tab == tab,
          count: tab == FrameTab.needs ? frame.needs : 0,
          onTap: () {
            if (tab != frame.tab) Haptic.choose.play();
            frame.go(tab);
          },
        ),
    ];
    return Semantics(
      identifier: 'tabs',
      container: true,
      explicitChildNodes: true,
      child: Floating(
        corner: isRail ? Corner.sheet : 34,
        child: Padding(
          padding: const EdgeInsets.all(Space.inside),
          child: isRail
              ? SizedBox(width: 60, child: Column(mainAxisSize: MainAxisSize.min, children: tabs))
              : Row(children: [for (final tab in tabs) Expanded(child: tab)]),
        ),
      ),
    );
  }
}

class _Tab extends StatelessWidget {
  const _Tab(this.tab, {required this.isCurrent, required this.count, required this.onTap});

  final FrameTab tab;
  final bool isCurrent;

  /// What waits there.
  final int count;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), isRail = Room.of(context).hasRail;
    final corner = isRail ? Corner.control : 30.0, color = isCurrent ? palette.text : palette.faint;
    return Press(
      id: 'tab-${tab.name}',
      label: count == 0 ? tab.title : '${tab.title}, $count ${count == 1 ? 'item' : 'items'}',
      isChosen: isCurrent,
      corner: corner,
      onTap: onTap,
      builder: (_, _) => AnimatedContainer(
        duration: Motion.fade.duration,
        constraints: BoxConstraints(minHeight: isRail ? 48 : Measure.button),
        padding: const EdgeInsets.symmetric(vertical: Space.inside),
        decoration: BoxDecoration(
          color: palette.sunken.withValues(alpha: isCurrent ? 1 : 0),
          borderRadius: BorderRadius.circular(corner),
        ),
        child: Stack(
          alignment: Alignment.center,
          clipBehavior: Clip.none,
          children: [
            Column(
              mainAxisSize: MainAxisSize.min,
              spacing: 2,
              children: [
                GlyphIcon(tab.glyph, color: color),
                Words(
                  tab.title,
                  isCurrent ? TypeStyle.tabCurrent : TypeStyle.tab,
                  color: color,
                  maxLines: 1,
                  most: isRail ? 13 : 16,
                ),
              ],
            ),
            if (count > 0) Positioned(top: -4, child: Transform.translate(offset: const Offset(13, 0), child: _Badge(count))),
          ],
        ),
      ),
    );
  }
}

class _Badge extends StatelessWidget {
  const _Badge(this.count);

  final int count;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Container(
      constraints: const BoxConstraints(minWidth: 18, minHeight: 18),
      padding: const EdgeInsets.symmetric(horizontal: 5),
      decoration: BoxDecoration(color: palette.needs.color, borderRadius: BorderRadius.circular(9)),
      child: Center(
        widthFactor: 1,
        heightFactor: 1,
        child: Words(count > 99 ? '99+' : '$count', TypeStyle.tabCurrent, color: palette.onStatus, most: 11, isTabular: true),
      ),
    );
  }
}
