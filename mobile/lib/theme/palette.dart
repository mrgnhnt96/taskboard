import 'package:flutter/widgets.dart';

/// The colours of design/phone/theme.tokens.json, for light and for dark.
class Palette {
  const Palette._({
    required this.surface,
    required this.raised,
    required this.sunken,
    required this.text,
    required this.prose,
    required this.faint,
    required this.outline,
    required this.divider,
    required this.primary,
    required this.primaryPressed,
    required this.link,
    required this.onStatus,
    required this.needs,
    required this.working,
    required this.done,
    required this.failed,
    required this.goal,
    required this.release,
  });

  static const light = Palette._(
    surface: Color(0xfff6f7f9),
    raised: Color(0xffffffff),
    sunken: Color(0xffe9ecf0),
    text: Color(0xff1c2129),
    prose: Color(0xff3d4652),
    faint: Color(0xff5f6b7a),
    outline: Color(0xff7f8896),
    divider: Color(0xffe2e6eb),
    primary: Color(0xff3563e9),
    primaryPressed: Color(0xff2c55d4),
    link: Color(0xff2c55d4),
    onStatus: Color(0xffffffff),
    needs: Shades(Color(0xffc2410c), tint: Color(0xfffdece3), onTint: Color(0xff9a3409)),
    working: Shades(Color(0xff3563e9), tint: Color(0xffe8eefd), onTint: Color(0xff2447b8)),
    done: Shades(Color(0xff1a7d45), tint: Color(0xffe3f4ea), onTint: Color(0xff17693a)),
    failed: Shades(Color(0xffb42318), tint: Color(0xfffde8e7), onTint: Color(0xffb42318)),
    goal: Shades(Color(0xff5b3fc4), tint: Color(0xfff1edfd), onTint: Color(0xff5b3fc4)),
    release: Shades(Color(0xff0e7490), tint: Color(0xffe0f3f7), onTint: Color(0xff0e7490)),
  );

  static const dark = Palette._(
    surface: Color(0xff0f1216),
    raised: Color(0xff1a1f26),
    sunken: Color(0xff232932),
    text: Color(0xffe6e9ee),
    prose: Color(0xffc3cad4),
    faint: Color(0xffa1abb8),
    outline: Color(0xff6f7a88),
    divider: Color(0xff2a3039),
    primary: Color(0xff466ae6),
    primaryPressed: Color(0xff3b5bd0),
    link: Color(0xff7c9cff),
    onStatus: Color(0xff0f1216),
    needs: Shades(Color(0xfff59e5b), tint: Color(0xff3a2415), onTint: Color(0xfff7b98a)),
    working: Shades(Color(0xff7c9cff), tint: Color(0xff1f2a47), onTint: Color(0xffa9bcff)),
    done: Shades(Color(0xff4cc38a), tint: Color(0xff16301f), onTint: Color(0xff7fd9a9)),
    failed: Shades(Color(0xfff47067), tint: Color(0xff3b1a19), onTint: Color(0xfff47067)),
    goal: Shades(Color(0xffa996f5), tint: Color(0xff2a2347), onTint: Color(0xffa996f5)),
    release: Shades(Color(0xff4fc3d9), tint: Color(0xff123139), onTint: Color(0xff4fc3d9)),
  );

  static Palette of(BuildContext context) =>
      MediaQuery.platformBrightnessOf(context) == Brightness.dark ? dark : light;

  /// The page.
  final Color surface;

  /// Sheets, bars and fields.
  final Color raised;

  /// Quiet buttons, and a row under the finger.
  final Color sunken;

  final Color text;

  /// Longer text.
  final Color prose;

  /// What's less important than the text beside it.
  final Color faint;
  final Color outline;
  final Color divider;

  /// The main action, and New.
  final Color primary;
  final Color primaryPressed;
  final Color link;

  /// On a full state colour.
  final Color onStatus;
  final Shades needs;
  final Shades working;
  final Shades done;
  final Shades failed;
  final Shades goal;
  final Shades release;

  static const onPrimary = Color(0xffffffff);

  /// The camera's picture, and what dims a page.
  static const media = Color(0xff1c2129);
  static const onMedia = Color(0xffffffff);

  Shades shades(Tone tone) => switch (tone) {
    Tone.needs => needs,
    Tone.working => working,
    Tone.done => done,
    Tone.failed => failed,
    Tone.goal => goal,
    Tone.release => release,
    Tone.idle => Shades(outline, tint: sunken, onTint: prose),
    Tone.plain => Shades(outline, tint: surface, onTint: faint),
  };
}

/// What a page or a row says about its state. A colour never says it alone: there's an icon and a word too.
enum Tone { needs, working, done, failed, goal, release, idle, plain }

/// One state's colour, its tint for behind text, and the colour of text on that.
class Shades {
  const Shades(this.color, {required this.tint, required this.onTint});

  final Color color;
  final Color tint;
  final Color onTint;
}
