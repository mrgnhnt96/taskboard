import '../api/mac_error.dart';
import '../frame/lost.dart';
import '../store/mac_store.dart';

/// What was asked of a Mac, as it's said when it didn't happen.
enum Doing {
  send('Not sent', 'Send again'),
  schedule('Not scheduled', 'Schedule again'),
  approve('Not approved', 'Approve again'),
  sendBack('Not sent back', 'Send back again'),
  markDone('Not marked done', 'Mark done again'),
  notNeeded('Not saved', 'Save again'),
  cantDo('Not saved', 'Save again'),
  waitOn('Not saved', 'Save again'),
  carryOn('Not continued', 'Continue again'),
  tryAgain('Not started again', 'Start again'),
  skip('Not skipped', 'Skip again'),
  restart('Not restarted', 'Restart again'),
  run('Not run', 'Run again'),
  putOff('Not put off', 'Put off again'),
  bringBack('Not brought back', 'Bring back again'),
  reopen('Not reopened', 'Reopen again'),
  pullBack('Not pulled back', 'Pull back again'),
  takeBack('Not changed', 'Change again'),
  open('Not opened', 'Open again'),
  stopPlanning('Not stopped', 'Try again'),
  plan('Not planned', 'Plan again'),
  unschedule('It still runs', 'Try again'),
  drop('Not dropped', 'Try again'),
  research('Not started', 'Research again'),
  shelve('Not shelved', 'Shelve again');

  const Doing(this.undone, this.again);

  final String undone;
  final String again;
}

extension Why on MacError {
  /// Why it didn't happen, in words. Null when the owner knows: they closed the Face ID prompt.
  String? why(MacStore mac) => switch (this) {
    Unreachable() => Reading.of(mac).whyNothingCanBeSent ?? 'Can’t reach ${mac.name}.',
    Refused(:final text) => text.isEmpty ? '${mac.name} said no.' : text,
    Trouble.lost => '${mac.name} didn’t answer in time.',
    Trouble.pairAgain => '${mac.name} no longer knows this iPhone.',
    Trouble.faceUnavailable => 'Face ID isn’t on for Taskboard.',
    Trouble.locked => 'This iPhone was locked.',
    Trouble.unreadable => '${mac.name}’s answer can’t be read.',
    Trouble.faceCancelled => null,
  };
}
