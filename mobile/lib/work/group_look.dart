import '../models/work.dart';
import '../theme/glyph.dart';
import '../theme/palette.dart';

/// How the groups a goal's tasks are filtered by are said.
extension GroupLook on TaskGroup {
  String get title => switch (this) {
    TaskGroup.needs => 'Needs me',
    TaskGroup.stuck => 'Failed or stopped',
    TaskGroup.working => 'Working',
    TaskGroup.waiting => 'Waiting',
    TaskGroup.done => 'Done',
  };

  /// When no task is in it.
  String get none => switch (this) {
    TaskGroup.needs => 'Nothing needs you',
    TaskGroup.stuck => 'Nothing failed or stopped',
    TaskGroup.working => 'Nothing is working',
    TaskGroup.waiting => 'Nothing is waiting',
    TaskGroup.done => 'Nothing is done yet',
  };

  Glyph get glyph => switch (this) {
    TaskGroup.needs => Glyph.question,
    TaskGroup.stuck => Glyph.stop,
    TaskGroup.working => Glyph.work,
    TaskGroup.waiting => Glyph.hour,
    TaskGroup.done => Glyph.tick,
  };

  Tone get tone => switch (this) {
    TaskGroup.needs => Tone.needs,
    TaskGroup.stuck => Tone.failed,
    TaskGroup.working => Tone.working,
    TaskGroup.waiting => Tone.idle,
    TaskGroup.done => Tone.done,
  };
}
