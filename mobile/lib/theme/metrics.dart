import 'package:flutter/widgets.dart';

abstract final class Space {
  static const inside = 4.0;
  static const related = 8.0;
  static const item = 12.0;
  static const gutter = 16.0;
  static const group = 24.0;
  static const section = 32.0;
}

abstract final class Measure {
  /// The least a finger needs.
  static const hit = 44.0;
  static const button = 52.0;

  /// New and Search, beside the tabs.
  static const round = 60.0;
  static const icon = 24.0;

  /// The widest a bar gets.
  static const bar = 520.0;
}

abstract final class Corner {
  static const tag = 8.0;
  static const media = 12.0;
  static const control = 16.0;
  static const sheet = 24.0;
}

/// How much room the phone gives, for the few places that lay themselves out in another way.
class Room {
  const Room._({required this.isShort, required this.isLargeText, required this.isNarrow, required this.isFull, required this.edges});

  factory Room.of(BuildContext context) {
    final size = MediaQuery.sizeOf(context), letters = MediaQuery.textScalerOf(context).scale(100) / 100;
    return Room._(
      isShort: size.height < 480,
      isNarrow: size.width < 350,
      isLargeText: letters >= 1.5,
      isFull: letters >= 1.5 && (size.height < 480 || size.height / letters < 220),
      edges: MediaQuery.viewPaddingOf(context),
    );
  }

  /// An iPhone on its side.
  final bool isShort;

  /// The smallest iPhones, or Display Zoom.
  final bool isNarrow;

  /// One of the accessibility sizes.
  final bool isLargeText;

  /// So few lines fit that the buttons would leave none of the page.
  final bool isFull;

  final EdgeInsets edges;

  /// The tabs, Search and New stand at the side.
  bool get hasRail => isShort;

  double get left => edges.left > Space.gutter ? edges.left : Space.gutter;
  double get right => edges.right > Space.gutter ? edges.right : Space.gutter;

  /// Under the last thing on the screen.
  double get bottom => edges.bottom - 8 > Space.item ? edges.bottom - 8 : Space.item;
}
