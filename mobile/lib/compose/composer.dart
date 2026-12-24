import 'dart:async';
import 'dart:math';

import 'package:flutter/widgets.dart' hide Listener;

import '../api/act.dart';
import '../api/mac_error.dart';
import '../frame/frame.dart';
import '../frame/lost.dart';
import '../frame/new_menu.dart';
import '../frame/together.dart';
import '../models/later.dart';
import '../models/mac.dart';
import '../needs/doing.dart';
import '../parts/undo_bar.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'drafts.dart';
import 'listener.dart';

/// Where something new goes.
class Home {
  const Home(this.mac, this.project, {this.canRun = true});

  final MacStore mac;
  final String project;
  final bool canRun;

  Spot get spot => (mac: mac.id, project: project);
}

enum Field { words, detail }

/// Main is what the big button says, save doesn't start the task, and anew says it isn't what the backlog has.
enum How { main, save, anew }

/// Words on their way to a form of another kind, or from a plan.
class Bringing {
  const Bringing(this.thing, this.writing, {this.from});

  final NewThing thing;
  final Writing writing;

  /// The draft they were written in, which this empties.
  final Draft? from;
}

/// A question that the form asks before it goes on.
sealed class Asking {
  const Asking();
}

class AskKeep extends Asking {
  const AskKeep();
}

class AskClash extends Asking {
  const AskClash(this.words, this.draft);

  final Bringing words;

  /// What's written of that kind already.
  final Writing draft;
}

class AskMatch extends Asking {
  const AskMatch(this.matches);

  final List<({String ref, String title})> matches;
}

class NotSent {
  const NotSent(this.words, {required this.again, required this.how});

  final String words;
  final String again;
  final How how;
}

/// What came of sending, and where it can be opened.
sealed class Sent {
  const Sent(this.home);

  final Home home;
}

class SentGoal extends Sent {
  const SentGoal(super.home, this.plan);

  final int plan;
}

class SentIdea extends Sent {
  const SentIdea(super.home, this.ref);

  final String ref;
}

class SentTask extends Sent {
  const SentTask(super.home, this.ref, {required this.title, required this.isStarted});

  final String ref;
  final String title;
  final bool isStarted;
}

class SentIssue extends Sent {
  const SentIssue(super.home, this.ref, {required this.title});

  final String ref;
  final String title;
}

/// The words in one of the fields, held in place while dictation adds to them.
class _Hearing {
  const _Hearing(this.field, this.before, this.after, this.wrote);

  final Field field;
  final String before;
  final String after;

  /// What the field holds now, all of it put there by this.
  final String wrote;
}

/// The form for something new: its words, where they go, dictation and sending.
class Composer extends ChangeNotifier {
  Composer(this._draft, this._frame, {required this._close, required this._open})
    : _drafts = _frame.drafts,
      _listener = _frame.macs.world.listener {
    projects.addListener(_changed);
  }

  static final silence = List.filled(40, 0.0);

  final Frame _frame;
  final Drafts _drafts;
  final Listener _listener;
  final void Function() _close;
  final void Function(Sent) _open;
  final projects = Together<Project>(
    (mac) => mac.projects(),
    comesFirst: (one, other) => one.name.compareTo(other.name) < 0,
  );

  Draft _draft;
  Asking? _asking;
  var _isMissing = false, _isSending = false, _isOver = false, _isGone = false;
  NotSent? _failure;

  var _field = Field.words;
  TextRange? _cursor;
  var _moves = 0;

  var _isListening = false;
  ListenTrouble? _listenTrouble;
  var _levels = silence;
  _Hearing? _hearing;

  /// What was sent when its answer got lost. The same again can't do it twice.
  ({Writing writing, NewThing thing, How how, Future<(Sent, String)> Function() send})? _kept;

  NewThing get thing => _draft.thing;
  Asking? get asking => _asking;

  /// Sending was tried without any words.
  bool get isMissing => _isMissing;
  NotSent? get failure => _failure;
  bool get isSending => _isSending;

  /// Where new words go: the field used last, and what's selected in it.
  Field get field => _field;
  TextRange? get cursor => _cursor;

  /// Counts the times dictation moved the cursor, for the field to follow.
  int get moves => _moves;
  bool get isListening => _isListening;
  ListenTrouble? get listenTrouble => _listenTrouble;
  List<double> get levels => _levels;

  void _changed() {
    if (!_isGone) notifyListeners();
  }

  // The draft

  Writing get writing => _draft.writing;

  /// It's in the project that's on the page from its first word.
  set _writing(Writing writing) => _drafts.keep(_draft, writing.spot == null ? writing.at(home?.spot) : writing);

  String text(Field field) => field == Field.words ? writing.words : writing.detail;

  void _put(String text, Field field) {
    _writing = field == Field.words ? writing.copyWith(words: text) : writing.copyWith(detail: text);
    _isMissing = false;
  }

  /// The owner typed.
  void type(String text, Field field) {
    final old = this.text(field);
    if (text == old) return;
    _put(text, field);
    _failure = null;
    if (_isListening) {
      // What was heard so far stays, and what comes next goes in where they typed.
      var same = 0;
      while (same < min(old.length, text.length) && old[old.length - 1 - same] == text[text.length - 1 - same]) {
        same++;
      }
      _hear(TextRange.collapsed(text.length - same), field);
    }
    _changed();
  }

  /// The owner moved the cursor, or went to another field.
  void moved(TextRange? range, Field field) {
    if (_isListening) {
      // Within a field, its cursor moves by itself while words come in.
      if (field == _field) return;
      _hear(range ?? TextRange.collapsed(text(field).length), field);
      return _changed();
    }
    final isOther = field != _field;
    _field = field;
    _cursor = range;
    if (isOther) _changed();
  }

  void setRuns(bool runs) => _set(writing.copyWith(runs: runs));
  void setDigs(bool digs) => _set(writing.copyWith(digs: digs));
  void setKind(IssueKind kind) => _set(writing.copyWith(kind: kind));

  void _set(Writing writing) {
    _writing = writing;
    _changed();
  }

  // Where it goes

  List<Home> get homes => [for (final Placed(:mac, :item) in projects.rows) Home(mac, item.name, canRun: item.canRun)];

  /// The one it's written for. Only a project that's gone gives way to another.
  Home? get home {
    final homes = this.homes;
    if (writing.spot case final spot?) {
      if (homes.where((one) => one.spot == spot).firstOrNull case final home?) return home;
      // Its Mac hasn't said yet what it has.
      if (_frame.macs[spot.mac] case final store? when projects.wholeOf(store) == null) return Home(store, spot.project);
    }
    return homes.where((one) => one.canRun).firstOrNull ?? homes.firstOrNull;
  }

  void choose(Home home) {
    // Another project's plan can't be tried again: this is a new one.
    final isOther = writing.retries != null && home.spot != this.home?.spot;
    _writing = writing.at(home.spot).copyWith(retries: isOther ? () => null : null);
    _failure = null;
    _changed();
  }

  /// Why a project can't take this. When no Mac can be reached, the page says so for all of them.
  String? whyNot(Home home) {
    final Home(:mac, :canRun) = home;
    if (mac.isGone && !_frame.shown.every((mac) => mac.isGone)) return 'Can’t reach ${mac.name}';
    return thing == NewThing.goal && !canRun ? 'No checkout on ${mac.name}' : null;
  }

  /// There's nowhere to send it now.
  bool get isOff => switch (home) {
    final home? => home.mac.isGone || whyNot(home) != null,
    null => true,
  };

  // Its kind

  void change(NewThing to) {
    if (to == thing) return;
    if (!writing.hasWords) {
      _turn(_drafts.at(to, writing.spot));
      return _changed();
    }
    bring(Bringing(to, writing.carried(thing, to).copyWith(retries: () => null), from: _draft));
  }

  /// Puts words that are written already in the form.
  void bring(Bringing words) {
    final target = _drafts.at(words.thing, words.writing.spot ?? writing.spot);
    if (target.writing.hasWords) {
      stopListening();
      _asking = AskClash(words, target.writing);
      return _changed();
    }
    settle(words, adding: false);
  }

  /// Two drafts of one kind: one after the other, or the new one alone.
  void settle(Bringing words, {required bool adding}) {
    final Bringing(:thing, :writing, :from) = words;
    final draft = _drafts.at(thing, writing.spot ?? this.writing.spot), target = draft.writing;
    final settled = switch (adding) {
      false => writing.at(target.spot).copyWith(kind: target.kind),
      true when thing == NewThing.goal => target.copyWith(words: Writing.mix([target.words, writing.words])),
      true when target.words.trim().isEmpty => target.copyWith(
        words: writing.words,
        detail: Writing.mix([target.detail, writing.detail]),
      ),
      true => target.copyWith(detail: Writing.mix([target.detail, writing.words, writing.detail])),
    };
    if (from != null) _drafts.drop(from);
    _drafts.keep(draft, settled);
    _turn(draft);
    _changed();
  }

  void _turn(Draft to) {
    stopListening();
    _draft = to;
    _field = Field.words;
    _cursor = null;
    _failure = null;
    _isMissing = false;
    _asking = null;
  }

  // Leaving

  void leave() {
    stopListening();
    if (!writing.hasWords) return _end();
    _asking = const AskKeep();
    _changed();
  }

  void keepDraft() => _end();

  void deleteDraft() {
    _drafts.drop(_draft);
    _end();
  }

  /// Its question was closed without an answer.
  void forgetAsking() {
    if (_asking == null) return;
    _asking = null;
    _changed();
  }

  void _end() {
    if (_isOver) return;
    _isOver = true;
    stopListening();
    _asking = null;
    if (!_isGone) _close();
  }

  // Dictation

  Future<void> listen() async {
    if (_isListening) return;
    _listenTrouble = null;
    _isListening = true;
    _hear(_cursor ?? TextRange.collapsed(text(_field).length), _field);
    _changed();
    final trouble = await _listener.start(_heard);
    // It was stopped while iOS asked for permission.
    if (!_isListening) return _listener.stop();
    if (trouble == null) return;
    _listenTrouble = trouble;
    stopListening();
  }

  void stopListening() {
    if (!_isListening) return;
    _isListening = false;
    _listener.stop();
    _hearing = null;
    _levels = silence;
    _changed();
  }

  void _hear(TextRange range, Field field) {
    final text = this.text(field);
    final start = range.start.clamp(0, text.length), end = range.end.clamp(start, text.length);
    _hearing = _Hearing(field, text.substring(0, start), text.substring(end), text);
    _field = field;
    _cursor = TextRange.collapsed(start);
    _listener.again();
  }

  void _heard(Heard heard) {
    final now = _hearing;
    if (!_isListening || now == null) return;
    switch (heard) {
      case HeardLevel(:final level):
        _levels = [..._levels.skip(1), level];
      case HeardWords(:final words):
        final (text, place) = join(now.before, words, now.after);
        _put(text, now.field);
        _hearing = _Hearing(now.field, now.before, now.after, text);
        _cursor = TextRange.collapsed(place);
        _moves++;
      case HeardAll():
        final place = _cursor!.start;
        _hearing = _Hearing(now.field, now.wrote.substring(0, place), now.wrote.substring(place), now.wrote);
        return;
      case HeardEnd():
        return stopListening();
    }
    _changed();
  }

  /// Puts words in, with a space where one is missing. `place` is right after them.
  static (String text, int place) join(String before, String words, String after) {
    final start = '$before${before.isEmpty || before.trimRight() != before ? '' : ' '}$words';
    final needsSpace = after.isNotEmpty && !RegExp(r'^[\s.,!?]').hasMatch(after);
    return ('$start${needsSpace ? ' ' : ''}$after', start.length);
  }

  // Sending

  /// A task can only start where its project has a checkout.
  bool get canStart => home?.canRun ?? true;
  bool get needsFace => thing == NewThing.task ? canStart : thing == NewThing.goal && writing.runs;

  String get sendLabel => switch (thing) {
    NewThing.goal => writing.runs ? 'Plan and run' : 'Plan',
    NewThing.task => canStart ? 'Start now' : 'Save',
    NewThing.idea => writing.digs ? 'Save and research' : 'Save',
    NewThing.backlog => 'Add',
  };

  Future<void> send([How asked = How.main]) async {
    if (_isSending) return;
    stopListening();
    _asking = null;
    if (writing.words.trim().isEmpty) {
      _isMissing = true;
      Haptic.refused.play();
      return _changed();
    }
    final home = this.home;
    if (home == null || isOff) return;
    final sent = writing, thing = this.thing;
    final how = asked == How.main && thing == NewThing.task && !canStart ? How.save : asked;
    final send = switch (_kept) {
      final kept? when kept.writing == sent && kept.thing == thing && kept.how == how => kept.send,
      _ => _attempt(how, home),
    };
    await _perform(home, how, send, lost: () => _kept = (writing: sent, thing: thing, how: how, send: send));
  }

  /// Starts what the backlog has instead of a new task.
  Future<void> start(({String ref, String title}) match) async {
    final home = this.home;
    if (_isSending || home == null) return;
    _asking = null;
    final action = Act.promote(match.ref);
    await _perform(home, How.main, () async {
      final made = await home.mac.perform(action);
      return (SentTask(home, made.ref, title: match.title, isStarted: true), '${quoted(match.title)} started in ${home.project}');
    });
  }

  Future<void> _perform(Home home, How how, Future<(Sent, String)> Function() send, {void Function()? lost}) async {
    _isSending = true;
    _failure = null;
    _changed();
    try {
      final (sent, words) = await send();
      _isSending = false;
      _kept = null;
      _drafts
        ..drop(_draft)
        ..use(home.spot);
      Haptic.sent.play();
      final wasGone = _isGone;
      _end();
      // Whoever left while it was on its way isn't taken anywhere.
      if (sent is SentGoal && !wasGone) _open(sent);
      if (sent is SentGoal && !_frame.hides(home.spot)) return;
      _frame.offer(Undo(words, verb: 'Open', act: () => _open(sent)));
    } on MacError catch (error) {
      _isSending = false;
      _kept = null;
      if (error == Trouble.lost) lost?.call();
      _failed(error, how, home);
      _changed();
    }
  }

  Future<(Sent, String)> Function() _attempt(How how, Home home) {
    final writing = this.writing, mac = home.mac, project = home.project;
    final words = writing.words.trim(), name = quoted(words);
    final detail = switch (writing.detail.trim()) {
      '' => null,
      final detail => detail,
    };
    switch (thing) {
      case NewThing.goal:
        final action = switch (writing.retries) {
          final plan? => Act.retryPlan(plan, words: words, run: writing.runs),
          null => Act.planGoal(words, project: project, run: writing.runs),
        };
        return () async => (SentGoal(home, (await mac.perform(action)).id), '$name is being planned in $project');
      case NewThing.task:
        final starts = how != How.save;
        final action = Act.newTask(
          words,
          detail: detail,
          project: project,
          start: starts,
          notBacklog: how == How.anew ? true : null,
        );
        return () async => (
          SentTask(home, (await mac.perform(action)).ref, title: words, isStarted: starts),
          starts ? '$name started in $project' : '$name saved in $project',
        );
      case NewThing.idea:
        final action = Act.newIdea(words, detail: detail, project: project);
        return () async {
          final sent = SentIdea(home, (await mac.perform(action)).ref);
          if (!writing.digs) return (sent, '$name saved');
          // The idea is safe on the Mac by now, so that's what's said, whatever becomes of the research.
          try {
            await mac.perform(Act.digIdea(sent.ref));
            return (sent, '$name saved. Claude is researching it.');
          } on MacError catch (error) {
            return (sent, '$name saved. ${error.why(mac) ?? 'It isn’t being researched.'}');
          }
        };
      case NewThing.backlog:
        final action = Act.newIssue(words, writing.kind, project: project, detail: detail);
        return () async =>
            (SentIssue(home, (await mac.perform(action)).ref, title: words), '$name added to $project’s backlog');
    }
  }

  void _failed(MacError error, How how, Home home) {
    if (error is Refused) {
      if (error.code == RefusalCode.backlogMatch && error.matches.isNotEmpty) {
        _asking = AskMatch(error.matches);
        return;
      }
      // The plan this was to try again is gone or under way: the next try makes a new one.
      if (writing.retries != null && {RefusalCode.conflict, RefusalCode.notFound}.contains(error.code)) {
        _writing = writing.copyWith(retries: () => null);
      }
    }
    final why = error.why(home.mac);
    if (why == null) return;
    final (what, again) = switch (thing) {
      NewThing.goal => ('Not sent.', 'Send again'),
      NewThing.task => how == How.save ? ('Not saved.', 'Save again') : ('Not started.', 'Start again'),
      NewThing.idea => ('Not saved.', 'Save again'),
      NewThing.backlog => ('Not added.', 'Add again'),
    };
    _failure = NotSent('$what $why', again: again, how: how);
    Haptic.refused.play();
  }

  @override
  void dispose() {
    _isGone = true;
    stopListening();
    projects.dispose();
    super.dispose();
  }
}
