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
  carryOn('Not continued', 'Continue again', 'continued'),
  tryAgain('Not started again', 'Start again', 'started again'),
  skip('Not skipped', 'Skip again', 'skipped'),
  restart('Not restarted', 'Restart again', 'restarted'),
  run('Not run', 'Run again'),
  runGoal('Not started', 'Run again', 'started'),
  start('Not started', 'Start again', 'started'),
  anyway('Not started early', 'Run now again', 'started'),
  setTime('Start time not set', 'Set it again', 'started'),
  dropTime('Start time not removed', 'Remove it again', 'started'),
  pause('Not paused', 'Pause again', 'paused'),
  resume('Not resumed', 'Resume again', 'resumed'),
  stop('Not stopped', 'Stop again', 'stopped'),
  stopAll('Not stopped', 'Stop all again', 'stopped'),
  putOff('Not put off', 'Put off again'),
  dismiss('Not dismissed', 'Dismiss again'),
  rejectFix('Not rejected', 'Reject again'),
  bringBack('Not brought back', 'Bring back again'),
  reopen('Not reopened', 'Reopen again', 'reopened'),
  pullBack('Not pulled back', 'Pull back again'),
  takeBack('Not changed', 'Change again'),
  open('Not opened', 'Open again', 'opened'),
  stopPlanning('Not stopped', 'Try again'),
  plan('Not planned', 'Plan again'),
  unschedule('It still runs', 'Try again'),
  drop('Not dropped', 'Try again', 'dropped'),
  research('Not started', 'Research again'),
  stopResearch('Not stopped', 'Stop again', 'stopped'),
  shelve('Not shelved', 'Shelve again'),
  cut('Not cut', 'Cut again'),
  cutLater('Not set', 'Set it again'),
  cancelCut('Not cancelled', 'Cancel again'),
  hours('Its hours didn’t change', 'Try again');

  const Doing(this.undone, this.again, [this.already]);

  final String undone;
  final String again;

  /// How it's said of a goal, a task or an issue where it happened before the phone asked.
  final String? already;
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
