import 'dart:async';
import 'dart:math';

import 'package:clock/clock.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../compose/attached.dart';
import '../compose/attaching.dart';
import '../compose/drafts.dart' show Drafts;
import '../compose/picker.dart';
import '../frame/lost.dart';
import '../frame/times.dart';
import '../models/json.dart';
import '../models/mac_event.dart';
import '../models/needs.dart';
import '../models/shared.dart';
import '../models/work.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../store/shown.dart';
import '../theme/glyph.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import 'back.dart';
import 'deed.dart';
import 'doing.dart';
import 'draft.dart';
import 'held.dart';
import 'look.dart';
import 'needs_desk.dart';
import 'outcome.dart';

/// One thing that waits on the owner: what they're about to say to it, what they asked for, and what became of it. The
/// list and its own page show the same one.
class Matter extends Shown with Attaching {
  Matter(this._desk, super.mac, this._item, {this._draft = const Draft(), HeldAnswer? held})
    : _isPutOff = _item.later != null {
    if (held != null) _show(held);
    deed.addListener(changed);
    store.show(this);
  }

  final NeedsDesk _desk;
  final deed = Deed();
  NeedsItem _item;
  Draft _draft;
  Outcome? _outcome;
  bool _isPutOff;

  /// What the answer that waits for work hours says, and what it was put together from here.
  String? _said;
  Draft? _sent;
  List<ReplyFile> _files = const [];

  /// The last reply that was put together, until it got there. The same one again is the same action.
  ({Doing doing, Draft draft, String? about, Act<Object?> action})? _made;

  /// The Mac may have pictures and files from a reply to this, so a reply without them has to say so.
  var _hasSentFiles = false;

  /// It went away while something was asked of it, which may be why.
  ({String? how, DateTime at})? _gone;
  var _missed = 0;

  MacStore get mac => store;
  NeedsItem get item => _item;
  Outcome? get outcome => _outcome;
  bool get isPutOff => _isPutOff;
  String? get said => _said;

  /// The pictures and files of the answer that waits for work hours.
  List<Attachment> get heldFiles => [
    for (final ReplyFile(:id, :name) in _files)
      Attachment({
        'id': id,
        'kind': 'other',
        'title': name,
        'at': _item.at.toUtc().toIso8601String(),
        'file': '/tasks/files/$id',
      }),
  ];

  /// Counts the times the stream couldn't say what changed.
  int get missed => _missed;

  String get id => '${mac.id} ${_item.id}';
  String get key => _item.key;

  /// Nothing can be asked now.
  bool get isOff => deed.doing != null || isAttaching || mac.isGone;
  bool get isWaiting => _outcome == null && !_isPutOff;
  bool get isHeld => _outcome?.isHeld ?? false;

  /// It's held on the Mac, which gives it back.
  bool get canTakeBack => isHeld && mac.listsHeld;
  bool get canPutOff => _outcome == null && can(Can.putOff) && _item.putOffId != null;
  bool can(Can what) => _item.can.contains(what);
  bool _asksFace(Can what) => _item.faceId.contains(what);

  // How it looks

  Tone get tone => _outcome?.tone ?? _item.kind.tone;
  Glyph get glyph => _outcome == null ? _item.kind.glyph : Glyph.tick;

  /// `Question 2h`, then what became of it.
  String get state => _outcome?.words ?? '${_item.kind.words} $age';
  String get age => ageWords(_item.at, now: clock.now());

  /// The goal whose thread it's a part of.
  String? get goalRef =>
      _item.goal?.ref ??
      switch (_item.kind) {
        NeedsKind.stage || NeedsKind.plan => _item.ref,
        _ => null,
      };

  // What the Mac says

  @override
  bool get hasContent => true;

  @override
  Future<bool> load() async => true;

  /// Reads the lists, then what's left to know of this one, and the goals and tasks its page shows.
  @override
  Future<void> refresh() async {
    mac.tryNow();
    if (!mac.isConnected) return;
    await Future.wait([
      _desk.refresh().then((_) => check()),
      mac.refresh<Detail<Goal>>(),
      mac.refresh<Detail<Task>>(),
    ]);
  }

  /// The lists read it again.
  @override
  void catchUp() {}

  @override
  void take(MacEvent event) {
    switch (event) {
      case NeedsChanged(:final item) when item.key == key:
        _item = item;
        if (deed.doing == null) {
          _isPutOff = item.later != null;
          if (!_isPutOff && _outcome != null) _waitAgain();
        }
      case NeedsGone(key: final gone, :final how, :final at) when gone == key:
        final since = at ?? clock.now();
        deed.doing == null ? _ended(how, since) : _gone = (how: how, at: since);
        // Nothing is left to send them for.
        stopSending();
      case Reset():
        _missed += 1;
        if (_outcome case final outcome? when !outcome.isHeld) _desk.forget(this);
      default:
        return;
    }
    changed();
  }

  /// It's in the list again, as it is now.
  void learn(NeedsItem item) {
    if (deed.doing != null || _outcome != null && !isHeld) return;
    if (_outcome == null && item == _item) return;
    if (_outcome != null) _waitAgain();
    _item = item;
    _isPutOff = item.later != null;
    changed();
  }

  /// The Mac holds an answer to it, maybe one given on the Mac. It said the item was gone before it says this.
  void learnHeld(NeedsItem item, HeldAnswer held) {
    if (deed.doing != null) return;
    _hold(item, held);
    changed();
  }

  void _hold(NeedsItem item, HeldAnswer held) {
    _item = item;
    _isPutOff = false;
    _show(held);
  }

  /// The Mac doesn't hold it any more: it went out, or it was taken back there.
  Future<void> isNotHeld() async {
    if (!isHeld || deed.doing != null) return;
    try {
      final item = await _desk.find(key, mac);
      if (!isHeld || deed.doing != null) return;
      if (item == null) {
        _wentOut();
      } else if (HeldAnswer.listed(mac, item) case final held?) {
        return learnHeld(item, held);
      } else {
        return learn(item);
      }
      changed();
    } on MacError {
      // The next time the list is read it asks again.
    }
  }

  /// Looks whether it still waits, when the stream couldn't say.
  Future<void> check() async {
    bool isOpen() => _outcome == null && !_isPutOff && deed.doing == null;
    if (!isOpen()) return;
    try {
      final item = await _desk.find(key, mac);
      if (!isOpen()) return;
      if (item == null) {
        _ended(null, clock.now());
      } else if (HeldAnswer.listed(mac, item) case final held?) {
        return learnHeld(item, held);
      } else {
        _item = item;
      }
      changed();
    } on MacError {
      // It's looked for again when the Mac is back.
    }
  }

  void _show(HeldAnswer held) {
    if (held.said != _said) _sent = null;
    _said = held.said;
    _files = held.files;
    _outcome = Outcome.scheduled(held.time);
  }

  void _waitAgain() {
    _outcome = null;
    _made = null;
    if (_item.held != null) _item = NeedsItem({..._item.json, 'held': null});
    _desk.release(id);
  }

  void _wentOut() {
    _outcome = Outcome.sent;
    _desk.release(id);
  }

  void _ended(String? how, DateTime at) {
    if (_outcome != null) return;
    deed.forget();
    // The Mac listed it as held while something was asked of it here.
    if (_desk.heldAnswer(id) case final held?) {
      takeBack();
      return _hold(held.item, held);
    }
    _end(Outcome.elsewhere(how, mac: mac.name, at: at));
  }

  void _end(Outcome outcome) {
    _outcome = outcome;
    // What was being written stays, for when someone else's answer isn't the end of it.
    takeBack();
    if (!outcome.isElsewhere) _forgetDraft();
    _desk.ended(this);
  }

  void _forgetDraft() {
    final all = [...wanted];
    _draft = const Draft();
    forgetAttachNote();
    forgetTakenOff();
    drafts.forget(all);
  }

  // Asking

  Future<void> _ask<T>(Doing act, Act<T> action, void Function(T) then) => _askWith(act, () => action, then);

  Future<void> _askWith<T>(Doing act, FutureOr<Act<T>> Function() ready, void Function(T) then) => deed.askWith(
    act,
    ready,
    mac,
    stopped: () {
      if (_gone case (:final how, :final at)) {
        _gone = null;
        _ended(how, at);
      }
    },
    caught: (error) {
      final gone = _gone;
      _gone = null;
      // The Mac let go of a picture or file: the next try sends them again.
      if (error case Refused(code: RefusalCode.conflict)) {
        _made = null;
        forgetUploads();
      }
      if (error case Refused(code: RefusalCode.alreadyHandled, :final text)) {
        isHeld ? _wentOut() : _ended(gone?.how ?? text, gone?.at ?? clock.now());
        return true;
      }
      if (gone == null) return false;
      _ended(gone.how, gone.at);
      return true;
    },
    then: (value) {
      _gone = null;
      _feel(act).play();
      then(value);
    },
  );

  static Haptic _feel(Doing act) => switch (act) {
    Doing.putOff || Doing.dismiss || Doing.bringBack || Doing.notNeeded || Doing.cantDo || Doing.takeBack => Haptic.press,
    _ => Haptic.sent,
  };

  Future<void> _finish<T>(Doing act, Act<T> action, Outcome outcome) => _ask(act, action, (_) => _end(outcome));

  /// Sends a reply, after the pictures and files that go with it. `about` is what else tells it from another.
  Future<void> _reply<T>(
    Doing act,
    Act<T> Function(List<int>? files, List<int>? keep) make,
    void Function(T) then, {
    Draft? draft,
    String? about,
  }) async {
    if (isAttaching) return;
    final sent = draft ?? _draft, all = sent.attached;
    forgetAttachNote();
    forgetTakenOff();
    Act<T> made(List<int> files) {
      final keep = [for (final one in all) ?one.there?.one.id];
      final saysKept = all.isNotEmpty || _hasSentFiles;
      final action = make(files.isEmpty ? null : files, saysKept ? keep : null);
      if (all.isNotEmpty) _hasSentFiles = true;
      _made = (doing: act, draft: sent, about: about, action: action);
      return action;
    }

    await _askWith<T>(
      act,
      () {
        if (_made case (:final doing, draft: final before, about: final other, :final Act<T> action)
            when doing == act && before == sent && other == about) {
          return action;
        }
        if (all.isNotEmpty && !mac.takesReplyFiles) throw CannotGo.tooOld(mac);
        return all.every((one) => one.there != null) ? made(const []) : upload(mac, all).then(made);
      },
      (value) {
        _made = null;
        forgetUploads();
        then(value);
      },
    );
  }

  // Pictures and files

  @override
  List<Attached> get attached => _draft.attached;

  @override
  set attached(List<Attached> all) => draft = _draft.copyWith(attached: all);

  @override
  Drafts get drafts => _desk.drafts;

  @override
  Picker get picker => _desk.picker;

  @override
  bool get isSending => deed.doing != null;

  @override
  bool get isClosed => isGone;

  @override
  MacStore? macAt(String id) => id == mac.id ? mac : null;

  @override
  bool get canAttach =>
      _outcome == null &&
      mac.takesReplyFiles &&
      const [
        Can.answer,
        Can.pick,
        Can.changes,
        Can.done,
        Can.notNeeded,
        Can.cantDo,
        Can.waiting,
      ].any(can);

  /// One that got to the Mac for a reply that didn't is dropped there.
  @override
  void takeOff(Attached one) {
    super.takeOff(one);
    if (attached.every((other) => other.id != one.id)) takeBackOne(one);
  }

  // Answering

  List<Question> get questions => _item.questions;
  Draft get draft => _draft;
  set draft(Draft draft) {
    if (draft == _draft) return;
    _draft = draft;
    // It's about what was there before.
    if (deed.failure?.act
        case Doing.send ||
            Doing.schedule ||
            Doing.sendBack ||
            Doing.markDone ||
            Doing.notNeeded ||
            Doing.cantDo ||
            Doing.waitOn) {
      deed.forget();
    }
    changed();
  }

  bool get takesWords => can(Can.answer) || can(Can.pickWords);

  /// A picker in the terminal that wants one option takes that or words, not both.
  bool _takesOne(int question) =>
      can(Can.pick) && question < questions.length && !questions[question].multi;

  bool isPicked(int option, {int question = 0}) => _draft.picks[question]?.contains(option) ?? false;

  void choose(int option, {int question = 0}) {
    final before = _draft.picks[question] ?? const {};
    final now = before.contains(option)
        ? before.difference({option})
        : questions[question].multi
        ? {...before, option}
        : {option};
    final (picks, words, aside) = ({..._draft.picks}, {..._draft.words}, {..._draft.aside});
    now.isEmpty ? picks.remove(question) : picks[question] = now;
    if (_takesOne(question)) {
      if (now.isEmpty) {
        if (aside.remove(question) case final kept?) words[question] = kept;
      } else if (words.remove(question) case final own? when !own.isBlank) {
        aside[question] = own;
      }
    }
    draft = _draft.copyWith(picks: picks, words: words, aside: aside);
  }

  void write(String words, {int question = 0}) {
    final (picks, aside) = ({..._draft.picks}, {..._draft.aside});
    if (_takesOne(question) && !words.isBlank) {
      picks.remove(question);
      aside.remove(question);
    }
    draft = _draft.copyWith(picks: picks, words: {..._draft.words, question: words}, aside: aside);
  }

  String _part(int place) {
    final options = place < questions.length ? questions[place].options : const <Option>[];
    final picked = [
      for (final (option, one) in options.indexed)
        if (isPicked(option, question: place)) one.label,
    ];
    return [
      picked.join(', '),
      if (takesWords) (_draft.words[place] ?? '').trim(),
    ].where((part) => part.isNotEmpty).join('. ');
  }

  /// Every part has an answer.
  bool get isReady => [for (var place = 0; place < max(questions.length, 1); place++) _part(place)].every((part) => part.isNotEmpty);

  /// The answer in words. With several parts, each on its own line after what it's about.
  String get answer => questions.length < 2
      ? _part(0)
      : [for (final (place, question) in questions.indexed) '${question.about}: ${_part(place)}'].join('\n');

  /// `at 8:00 AM`, when an answer can wait until work hours start.
  String? get morning => can(Can.answerLater) || can(Can.pickLater) ? mac.mac?.hours.next : null;

  Future<void> send([AnswerWhen when = AnswerWhen.now]) async {
    if (isReady) await _send(_draft, answer, when);
  }

  Future<void> _send(Draft draft, String answer, AnswerWhen when) {
    final ref = _item.ref;
    if (ref == null) return Future.value();
    final own = [
      for (var place = 0; place < questions.length; place++)
        switch ((draft.words[place] ?? '').trim()) {
          '' => null,
          final words => words,
        },
    ];
    Act<HeldReply> make(List<int>? files, List<int>? keep) => can(Can.pick)
        ? Act.pick(
            ref,
            key,
            [for (var place = 0; place < questions.length; place++) [...?draft.picks[place]]..sort()],
            other: own.any((words) => words != null) ? own : null,
            when: when,
            files: files,
            keep: keep,
          )
        : Act.answer(ref, key, answer, when: when, files: files, keep: keep);
    return _reply(when == AnswerWhen.now ? Doing.send : Doing.schedule, make, draft: draft, (reply) {
      final (:until, :files) = reply;
      _said = answer;
      _files = files;
      if (until == null) {
        _desk.release(id);
        return _end(Outcome.sent);
      }
      final held = HeldAnswer.make(mac, _item, answer, until, files: files);
      // A time this app can't read still means it's held.
      if (held == null) return _end(Outcome.scheduled(morning ?? 'later'));
      _show(held);
      _sent = draft;
      _desk.hold(held);
      _end(Outcome.scheduled(held.time));
    });
  }

  /// The held answer's picks and words, as they were given here or as its words tell, and the files the Mac has for it.
  Draft get heldDraft => (_sent ?? Draft.parse(_said ?? '', _item.held, questions)).copyWith(
    attached: [for (final one in heldFiles) Attached.there(one, mac.id)],
  );

  /// Sends the held answer without waiting for work hours.
  Future<void> sendHeld() async {
    if (_said case final said? when canTakeBack) await _send(heldDraft, said, AnswerWhen.now);
  }

  /// Takes the held answer back, to be given again.
  Future<void> change({void Function()? then}) async {
    final ref = _item.ref;
    if (!canTakeBack || ref == null) return;
    final kept = heldDraft;
    await deed.ask(
      Doing.takeBack,
      Act.takeBack(ref, key),
      mac,
      caught: (error) {
        final went = switch (error) {
          Refused(code: RefusalCode.conflict || RefusalCode.alreadyHandled) => true,
          _ => false,
        };
        if (went) _wentOut();
        return went;
      },
      then: (_) {
        Haptic.press.play();
        _draft = kept;
        if (kept.attached.isNotEmpty) _hasSentFiles = true;
        _waitAgain();
        then?.call();
      },
    );
  }

  // Designs

  Future<void> approve() => _about((ref) => _finish(Doing.approve, Act.approveDesign(ref, key), Outcome.approved));

  Future<void> sendBack() => _about(
    (ref) => _reply(
      Doing.sendBack,
      (files, _) => Act.changeDesign(ref, key, _draft.note.trim(), files: files),
      (_) => _end(Outcome.sentBack),
    ),
  );

  Future<void> _about(Future<void> Function(String ref) what) async {
    if (_item.ref case final ref?) await what(ref);
  }

  // To-dos

  Future<void> markDone() => _about(
    (ref) => _reply(
      Doing.markDone,
      (files, _) => Act.did(ref, key, files: files),
      (_) => _end(Outcome.done),
    ),
  );

  /// Closes it without doing it. It leaves the list at once. `then` gets the row it has under Closed today, when its
  /// Mac lists those.
  Future<void> close(ClosedHow how, {void Function(ClosedTodo)? then}) => _about((ref) {
    final act = how == ClosedHow.cantDo ? Doing.cantDo : Doing.notNeeded;
    Act<void> make(List<int>? files, List<int>? _) => how == ClosedHow.cantDo
        ? Act.cantDo(ref, key, files: files)
        : Act.notNeeded(ref, key, files: files);
    return _reply(act, make, (_) {
      if (!mac.canReopen) return _end(Outcome.notNeeded);
      _outcome = Outcome.notNeeded;
      _forgetDraft();
      then?.call(closedNow(_item, how));
    });
  });

  /// `day` is when it asks again: `2026-12-24`.
  Future<void> wait(String day) {
    final who = _draft.who.trim();
    return _about(
      (ref) => _reply(
        Doing.waitOn,
        (files, _) => Act.stillWaiting(ref, key, note: who, until: day, files: files),
        (_) => _end(Outcome.waiting(who)),
        about: day,
      ),
    );
  }

  // Work that stopped

  Future<void> carryOn() async {
    if (_item case NeedsItem(:final ref?, :final wave?)) {
      final action = Act.continueWave(ref, wave, key, face: _asksFace(Can.continue_));
      await _finish(Doing.carryOn, action, Outcome.continued);
    }
  }

  Future<void> tryAgain() => _about((ref) => _finish(Doing.tryAgain, Act.tryAgain(ref), Outcome.tryingAgain));

  /// Lets the goal go on without the task that failed. `stage` is the stop it caused.
  Future<void> skip(NeedsItem stage) async {
    if (stage case NeedsItem(:final ref?, :final wave?)) {
      final action = Act.continueWave(ref, wave, stage.key, face: stage.faceId.contains(Can.continue_));
      await _finish(Doing.skip, action, Outcome.skipped);
    }
  }

  Future<void> restart() =>
      _about((ref) => _finish(Doing.restart, Act.resume(ref, Resume.fresh), Outcome.restarted));

  Future<void> run() => _about((ref) => _ask(Doing.run, Act.run(ref), (hint) => _end(Outcome.running(hint))));

  // Alerts

  /// It leaves the list at once.
  Future<void> dismiss({void Function()? then}) async {
    if (_item.putOffId case final id?) {
      await _ask(Doing.dismiss, Act.dismiss(id), (_) {
        _outcome = Outcome.dismissed;
        then?.call();
      });
    }
  }

  Future<void> undoDismiss() async {
    if (_item.putOffId case final id?) await _ask(Doing.bringBack, Act.bringBack(id), (_) => _waitAgain());
  }

  /// Has the issue that holds a pull request fixed before it merges, or sends it back to the backlog.
  Future<void> settleHold({required bool approve}) async {
    if (_item.issue case final issue?) {
      await _finish(
        approve ? Doing.approve : Doing.rejectFix,
        Act.settleHold(issue, approve: approve),
        approve ? Outcome.approved : Outcome.rejected,
      );
    }
  }

  // Putting off

  Future<void> putOff(PutOff until, {void Function()? then}) async {
    if (_item.putOffId case final id?) {
      await _ask(Doing.putOff, Act.putOff(id, until), (_) {
        _isPutOff = true;
        then?.call();
      });
    }
  }

  Future<void> bringBack({void Function()? then}) async {
    if (_item.putOffId case final id?) {
      await _ask(Doing.bringBack, Act.bringBack(id), (_) {
        _isPutOff = false;
        _item = NeedsItem({..._item.json, 'later': null});
        then?.call();
      });
    }
  }

  /// No list shows it any more. A page that still does keeps what it says.
  void leave() => store.drop(this);

  @override
  void dispose() {
    stopSending();
    deed.dispose();
    super.dispose();
  }
}

extension Blank on String {
  bool get isBlank => trim().isEmpty;
}

/// How a to-do reads that was closed just now.
ClosedTodo closedNow(NeedsItem item, ClosedHow how) => ClosedTodo({
  'ref': item.ref,
  'title': item.title,
  'project': item.project ?? '',
  'goal': item.goal?.json,
  'how': wordFor(how),
  'at': clock.now().toUtc().toIso8601String(),
});
