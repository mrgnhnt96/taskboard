import 'package:material_ui/material_ui.dart';

import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'buttons.dart';
import 'press.dart';

/// Raises a sheet from the bottom, as high as what's in it. `builder` makes a [SheetFrame].
Future<T?> openSheet<T>(BuildContext context, WidgetBuilder builder) {
  Haptic.press.play();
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
  const SheetFrame(this.title, {super.key, required this.id, this.back, this.isQuestion = false, required this.children});

  final String title;

  /// As in `macs`, for `sheet-macs`.
  final String id;

  /// Where Back goes. Without it the button closes the sheet.
  final VoidCallback? back;

  /// One of its answers closes it, so it has no button for that.
  final bool isQuestion;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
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
              padding: const EdgeInsets.fromLTRB(Space.gutter, Space.item, Space.gutter, Space.related),
              child: Row(
                spacing: Space.item,
                children: [
                  Expanded(
                    child: Semantics(
                      header: true,
                      identifier: 'sheet-title',
                      container: true,
                      child: Words(title, TypeStyle.title, color: palette.text, most: 28),
                    ),
                  ),
                  if (!isQuestion)
                    Pill(
                      back == null ? 'Close' : 'Back',
                      id: back == null ? 'sheet-close' : 'sheet-back',
                      isSmall: true,
                      onTap: back ?? () => Navigator.of(context).pop(),
                    ),
                ],
              ),
            ),
            Flexible(
              child: SingleChildScrollView(
                // A drag moves the sheet when there's nothing to scroll.
                physics: const ClampingScrollPhysics(),
                padding: EdgeInsets.only(bottom: room.edges.bottom > Space.gutter ? room.edges.bottom : Space.gutter),
                child: Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: children),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

/// A line in a sheet to choose or do.
class Choice extends StatelessWidget {
  const Choice(
    this.title, {
    super.key,
    required this.id,
    this.glyph,
    required this.onTap,
    this.about,
    this.at,
    this.isChosen,
    this.leads = false,
    this.isGrave = false,
    this.tone,
  });

  final String title;
  final String id;
  final Glyph? glyph;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final String? about;

  /// When that is, at the line's end.
  final String? at;

  /// Null when it does something instead of being one of a set.
  final bool? isChosen;

  /// It opens a page.
  final bool leads;

  /// It loses something for good.
  final bool isGrave;

  /// The icon's, when it stands for a state.
  final Tone? tone;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), grave = isGrave ? palette.failed.color : null;
    final icon = tone == null || tone == Tone.idle ? palette.faint : palette.shades(tone!).color;
    return Press(
      id: id,
      onTap: onTap,
      isChosen: isChosen,
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            if (glyph case final glyph?) GlyphIcon(glyph, color: grave ?? icon),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words(
                    title,
                    isChosen == null ? TypeStyle.body : TypeStyle.strong,
                    color: grave ?? palette.text,
                  ),
                  if (about case final about?) Words(about, TypeStyle.meta, color: palette.faint),
                ],
              ),
            ),
            if (at case final at?) Words(at, TypeStyle.meta, color: palette.faint, isTabular: true),
            if (isChosen ?? false)
              GlyphIcon(Glyph.tick, color: palette.link)
            // The ends of a set line up.
            else if (isChosen != null && at != null)
              const SizedBox(width: Measure.icon),
            if (leads) GlyphIcon(Glyph.go, size: 16, color: palette.faint),
          ],
        ),
      ),
    );
  }
}
