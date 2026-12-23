import '../models/needs.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';

/// How each kind of thing that waits is shown.
extension NeedsLook on NeedsKind {
  String get words => switch (this) {
    NeedsKind.question => 'Question',
    NeedsKind.design => 'Design ready',
    NeedsKind.todo => 'To-do',
    NeedsKind.stage => 'Review stop',
    NeedsKind.failed => 'Failed',
    NeedsKind.lost => 'Terminal closed',
    NeedsKind.plan => 'Plan ready',
    NeedsKind.alert || NeedsKind.unknown => 'Needs you',
  };

  Glyph get glyph => switch (this) {
    NeedsKind.question => Glyph.question,
    NeedsKind.design => Glyph.design,
    NeedsKind.todo => Glyph.todo,
    NeedsKind.stage => Glyph.flag,
    NeedsKind.failed => Glyph.stop,
    NeedsKind.lost => Glyph.closed,
    NeedsKind.plan => Glyph.goals,
    NeedsKind.alert || NeedsKind.unknown => Glyph.needs,
  };

  Tone get tone => switch (this) {
    NeedsKind.failed || NeedsKind.lost => Tone.failed,
    NeedsKind.stage || NeedsKind.plan => Tone.goal,
    _ => Tone.needs,
  };

  /// Under what it's listed.
  String get group => switch (this) {
    NeedsKind.failed || NeedsKind.lost || NeedsKind.stage => 'Stopped',
    NeedsKind.design || NeedsKind.plan => 'Decide',
    NeedsKind.todo => 'Your to-dos',
    NeedsKind.question || NeedsKind.alert || NeedsKind.unknown => 'Agents waiting',
  };

  /// The button that opens its page.
  String get opening => switch (this) {
    NeedsKind.question => 'Answer',
    NeedsKind.design => 'See the design',
    NeedsKind.todo => 'See the steps',
    NeedsKind.stage => 'See what’s finished',
    NeedsKind.failed => 'See what failed',
    NeedsKind.lost => 'See where it stopped',
    NeedsKind.plan => 'See the plan',
    NeedsKind.alert || NeedsKind.unknown => 'See what it is',
  };
}
