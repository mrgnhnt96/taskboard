import 'package:material_ui/material_ui.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'buttons.dart';
import 'heard_first.dart';
import 'press.dart';
import 'rows.dart';

/// Raises a sheet from the bottom, as high as what's in it. `builder` makes a [SheetFrame]. `isPressed` is false when
/// it comes back by itself.
Future<T?> openSheet<T>(BuildContext context, WidgetBuilder builder, {bool isPressed = true}) {
  if (isPressed) Haptic.press.play();
  final isStill = Motion.isStill(context);
  return showModalBottomSheet<T>(
    context: context,
    builder: builder,
    useRootNavigator: true,
    isScrollControlled: true,
    useSafeArea: true,
    elevation: 0,
    clipBehavior: Clip.antiAlias,
    backgroundColor: Palette.of(context).raised,
    barrierColor: Palette.media.withValues(alpha: .45),
    barrierLabel: 'Close',
    constraints: const BoxConstraints(maxWidth: 560),
    shape: const RoundedRectangleBorder(borderRadius: BorderRadius.vertical(top: Radius.circular(Corner.sheet))),
    sheetAnimationStyle: AnimationStyle(
      duration: isStill ? Duration.zero : Motion.move.duration,
      reverseDuration: isStill ? Duration.zero : Motion.move.duration,
      curve: Motion.move.curve,
    ),
  );
}

/// What's in a sheet: a title, a way out, and as much room as it needs.
class SheetFrame extends StatelessWidget {
  const SheetFrame(
    this.title, {
    super.key,
    required this.id,
    this.back,
    this.over,
    this.isHeard = false,
    this.isQuestion = false,
    required this.children,
  });

  final String title;

  /// As in `macs`, for `sheet-macs`.
  final String id;

  /// Where Back goes. Without it the button closes the sheet.
  final VoidCallback? back;

  /// Returns to what it took the place of in the same sheet: an arrow before the title, and the sheet still closes.
  final VoidCallback? over;

  /// VoiceOver goes to its title, as when it takes another's place.
  final bool isHeard;

  /// One of its answers closes it, so it has no button for that.
  final bool isQuestion;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
    final name = Semantics(
      header: true,
      identifier: 'sheet-title',
      container: true,
      child: Words(title, TypeStyle.title, color: palette.text, most: over == null ? 28 : 22),
    );
    final heard = HeardFirst(isOn: isHeard, child: name);
    final close = isQuestion
        ? null
        : Pill(
            back == null ? 'Close' : 'Back',
            id: back == null ? 'sheet-close' : 'sheet-back',
            isSmall: true,
            onTap: back ?? () => Navigator.of(context).pop(),
          );
    final arrow = over == null ? null : GlyphButton(Glyph.back, id: 'sheet-back', label: 'Back', onTap: over);
    // In large letters a long title goes under Back and Close, and scrolls away.
    final isUnder = over != null && room.isLargeText;
    return Semantics(
      identifier: 'sheet-$id',
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: EdgeInsets.only(bottom: MediaQuery.viewInsetsOf(context).bottom),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Padding(
              // The arrow stands where a page's does.
              padding: EdgeInsets.fromLTRB(
                arrow == null ? Space.gutter : Space.related,
                Space.item,
                Space.gutter,
                Space.related,
              ),
              child: Row(
                spacing: Space.item,
                children: [?arrow, isUnder ? const Spacer() : Expanded(child: heard), ?close],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                // A drag moves the sheet when there's nothing to scroll.
                physics: const ClampingScrollPhysics(),
                padding: EdgeInsets.only(bottom: room.edges.bottom > Space.gutter ? room.edges.bottom : Space.gutter),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    if (isUnder)
                      Padding(
                        padding: const EdgeInsets.fromLTRB(Space.gutter, 0, Space.gutter, Space.related),
                        child: heard,
                      ),
                    ...children,
                  ],
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// Between two groups of lines in a sheet.
class SheetRule extends StatelessWidget {
  const SheetRule({super.key});

  @override
  Widget build(BuildContext context) => Container(
    height: 1,
    margin: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
    color: Palette.of(context).divider,
  );
}

/// A line in a sheet to choose or do.
class Choice extends StatelessWidget {
  const Choice(
    this.title, {
    super.key,
    required this.id,
    this.glyph,
    this.picture,
    this.isWide = false,
    this.label,
    required this.onTap,
    this.about,
    this.trouble,
    this.at,
    this.isChosen,
    this.leads = false,
    this.opens = false,
    this.beside,
    this.isGrave = false,
    this.tone,
  });

  final String title;
  final String id;
  final Glyph? glyph;

  /// Instead of an icon, 40 wide.
  final Widget? picture;

  /// It's among lines with pictures, so its icon has as much room as they do.
  final bool isWide;

  /// What VoiceOver says instead of its words.
  final String? label;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final String? about;

  /// What's wrong, under it all.
  final String? trouble;

  /// When that is, at the line's end.
  final String? at;

  /// Null when it does something instead of being one of a set.
  final bool? isChosen;

  /// It opens a page.
  final bool leads;

  /// It opens more about itself.
  final bool opens;

  /// A button of its own at the line's end.
  final Widget? beside;

  /// It loses something for good.
  final bool isGrave;

  /// The icon's, when it stands for a state.
  final Tone? tone;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), grave = isGrave ? palette.failed.color : null;
    final icon = tone == null || tone == Tone.idle ? palette.faint : palette.shades(tone!).color;
    final line = Press(
      id: id,
      label: label,
      onTap: onTap,
      isChosen: isChosen,
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: Sides.of(context).copyWith(
          top: Space.related,
          bottom: Space.related,
          right: beside == null ? null : Space.related,
        ),
        child: Row(
          spacing: Space.item,
          children: [
            if (picture case final picture?)
              picture
            else if (glyph case final glyph?)
              SizedBox(
                width: isWide ? 40 : null,
                child: Center(widthFactor: 1, heightFactor: 1, child: GlyphIcon(glyph, color: grave ?? icon)),
              ),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words(
                    title,
                    switch (isChosen) {
                      null => picture == null ? TypeStyle.body : TypeStyle.strong,
                      true when isWide || picture != null => TypeStyle.bold,
                      _ => TypeStyle.strong,
                    },
                    color: grave ?? palette.text,
                  ),
                  if (about case final about?) Words(about, TypeStyle.meta, color: palette.faint),
                  if (trouble case final trouble?) Words(trouble, TypeStyle.metaStrong, color: palette.failed.color),
                ],
              ),
            ),
            if (at case final at?) Words(at, TypeStyle.meta, color: palette.faint, isTabular: true),
            if (isChosen ?? false)
              GlyphIcon(Glyph.tick, color: palette.link)
            // The ends of a set line up.
            else if (isChosen != null && (at != null || picture != null))
              const SizedBox(width: Measure.icon),
            if (leads) GlyphIcon(Glyph.go, size: 16, color: palette.faint),
            if (opens) GlyphIcon(Glyph.more, color: palette.text),
          ],
        ),
      ),
    );
    return switch (beside) {
      null => line,
      final beside => Row(
        children: [
          Expanded(child: line),
          beside,
          const SizedBox(width: Space.related),
        ],
      ),
    };
  }
}
