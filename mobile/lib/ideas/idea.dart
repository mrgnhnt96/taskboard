import 'package:clock/clock.dart';
import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../compose/drafts.dart';
import '../frame/frame.dart';
import '../models/later.dart';
import '../models/work.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../parts/undo_bar.dart';
import '../screens/plan/plan_page.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'reading.dart';

extension StopsResearch on MacStore {
  /// Macs from before it could be done don't say so.
  bool get canStopResearch => mac?.features.contains('stop_research') ?? false;
}

/// One idea, with its report and what the owner answers.
class IdeaDesk extends ChangeNotifier {
  IdeaDesk(this.mac, this._frame, this._place, String ref) : _ref = ref, _idea = mac.idea(ref) {
    _idea.addListener(_changed);
    deed.addListener(_tell);
    mac.addListener(_tell);
    _changed();
  }

  final MacStore mac;
  final Frame _frame;

  /// The page it's shown on.
  final Place _place;
  final String _ref;
  final deed = Deed();
  final Detail<Idea> _idea;

  /// The goal it became.
  Detail<Goal>? _goal;
  String? _goalRef;

  /// What was last asked for, and the answer that went with it.
  (IdeaAct, String)? _last;
  var _isMissing = false;
  var _isOver = false;

  Idea? get idea => _idea.value;
  bool get isBusy => deed.doing != null;

  /// Sending was tried without an answer.
  bool get isMissing => _isMissing;

  IdeaReading? get reading => switch (idea) {
    final idea? => IdeaReading(
      idea,
      goal: _goal?.value,
      hasDraft: answer.isNotEmpty,
      canStop: mac.canStopResearch,
      now: clock.now(),
    ),
    null => null,
  };

  /// The Mac doesn't have it any more.
  bool get isGone => switch (_idea.trouble) {
    Refused(status: 404) => idea == null,
    _ => false,
  };

  /// Why there's nothing to show.
  String? get trouble => idea == null && !isGone ? _idea.trouble?.why(mac) : null;

  QuestionBlock? get question => switch (idea) {
    final idea? => IdeaReading(idea, now: clock.now()).question,
    null => null,
  };

  // The choice and the owner's own words are kept apart, and sent as one answer.
  String get choice => _draft('');
  set choice(String words) => _keep('', words);
  String get own => _draft(_own);
  set own(String words) => _keep(_own, words);

  static const _own = ' own';

  /// What would be sent now.
  String get answer => [choice.trim(), own.trim()].where((one) => one.isNotEmpty).join('. ');

  String _draft(String part) => switch ((idea?.report?.id, question)) {
    (final round?, final question?) => _frame.drafts.answer(mac.id, _ref, round, '${question.id}$part'),
    _ => '',
  };

  void _keep(String part, String words) {
    final round = idea?.report?.id, question = this.question;
    if (round == null || question == null) return;
    _frame.drafts.setAnswer(mac.id, _ref, round, '${question.id}$part', words);
    _isMissing = false;
    _tell();
  }

  void _changed() {
    // Its goal can be dropped, and the idea planned again into another.
    if (idea case Idea(:final goal) when goal != _goalRef) {
      _goalRef = goal;
      _goal?.dispose();
      _goal = goal == null ? null : (mac.goal(goal)..addListener(_tell));
    }
    _tell();
  }

  Future<void> refresh() => Future.wait([_idea.refresh(), ?_goal?.refresh()]);

  Future<void> act(IdeaAct act) async {
    if (isBusy) return;
    if (act == IdeaAct.openPlan) {
      if (_goalRef case final goal?) _frame.push(PlanPlace.ofGoal(mac.id, goal));
      return;
    }
    final words = act == IdeaAct.answer || act == IdeaAct.plan ? answer : '';
    if (act == IdeaAct.answer && words.isEmpty) {
      _isMissing = true;
      Haptic.refused.play();
      return _tell();
    }
    _isMissing = false;
    // Its answer was lost: the same again can't do it twice.
    final isSame = deed.failure != null && _last == (act, words);
    _last = (act, words);
    await (isSame ? deed.again() : _start(act, words));
    await _afterwards();
  }

  Future<void> again() async {
    await deed.again();
    await _afterwards();
  }

  Future<void> _start(IdeaAct act, String words) => switch (act) {
    IdeaAct.answer => _answer(words, _done),
    IdeaAct.plan when words.isNotEmpty => _answer(words, () {
      // The answer is in, so only the plan is left to ask for.
      _last = (IdeaAct.plan, '');
      _plan().ignore();
    }),
    IdeaAct.plan => _plan(),
    IdeaAct.research => _ask(Doing.research, Act.digIdea(_ref), _done),
    IdeaAct.stop => _ask(Doing.stopResearch, Act.stopIdea(_ref), () => _done(Haptic.press)),
    IdeaAct.shelve => _ask(Doing.shelve, Act.shelveIdea(_ref), () => _leave('shelved')),
    IdeaAct.drop => _ask(Doing.drop, Act.dropIdea(_ref), () => _leave('dropped')),
    IdeaAct.openPlan => Future.value(),
  };

  Future<void> _plan() => _ask(Doing.plan, Act.planIdea(_ref), _done);

  Future<void> _answer(String words, VoidCallback then) {
    final round = idea!.report!.id, question = this.question!.id;
    return _ask(Doing.send, Act.answerIdea(_ref, round: round, question: question, answer: words), () {
      _frame.drafts
        ..setAnswer(mac.id, _ref, round, question, '')
        ..setAnswer(mac.id, _ref, round, '$question$_own', '');
      then();
    });
  }

  Future<void> _ask(Doing doing, Act<void> action, VoidCallback then) =>
      deed.ask(doing, action, mac, then: (_) => then());

  void _done([Haptic haptic = Haptic.sent]) {
    haptic.play();
    if (!_isOver) _idea.refresh().ignore();
  }

  /// It may have been answered or planned from somewhere else.
  Future<void> _afterwards() async {
    if (deed.failure != null && !_isOver) await _idea.refresh();
  }

  /// It's out of the list, so its page closes. A phone can't take this back, so nothing offers to.
  void _leave(String how) {
    Haptic.sent.play();
    _frame.drafts.dropAnswers(mac.id, _ref);
    _frame.offer(Undo('${quoted(idea?.title ?? _ref)} $how'));
    _frame.close(_place);
  }

  void _tell() {
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    mac.removeListener(_tell);
    deed.dispose();
    _idea.dispose();
    _goal?.dispose();
    super.dispose();
  }
}
