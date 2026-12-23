import '../models/later.dart';
import '../theme/glyph.dart';

/// What kind of thing was found, in a word.
extension IssueLook on IssueKind {
  String get title => switch (this) {
    IssueKind.bug => 'Bug',
    IssueKind.gap => 'Gap',
    IssueKind.follow => 'Follow-up',
    IssueKind.clean => 'Clean-up',
    IssueKind.unknown => 'Item',
  };

  Glyph get glyph => switch (this) {
    IssueKind.bug => Glyph.bug,
    IssueKind.gap => Glyph.gap,
    IssueKind.follow => Glyph.follow,
    IssueKind.clean => Glyph.clean,
    IssueKind.unknown => Glyph.backlog,
  };
}
