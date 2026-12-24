import 'dart:async';

import 'package:clock/clock.dart';

import '../api/call.dart';
import '../models/json.dart';
import 'fixtures.dart';
import 'mac.dart';

/// Ideas in every state, and goals that get planned, on a stand-in Mac. What's asked for happens a moment later, as it
/// does on a real one.
class NewWork {
  NewWork(this._mac, {this.failsToPlan = false, this.hasProblem = false, this.pace = const Duration(seconds: 2)}) {
    _mac.does = _do;
    _ideas.forEach(_keep);
    _keepList();
  }

  final StandInMac _mac;

  /// The first try at a plan fails.
  bool failsToPlan;

  /// The first plan has a problem that keeps it from running.
  bool hasProblem;

  /// How long each step takes.
  final Duration pace;

  static const _planSteps = ['Reading the order code', 'Splitting it into tasks', 'Checking the order they run in'];
  static const _base = '${Call.base}/phone';

  Json? _plan;
  Json? _goal;

  /// A goal that's planned again is another plan and another goal.
  var _planId = 7, _goalNumber = 9;
  String get _goalRef => 'G$_goalNumber';
  Timer? _work;

  late final List<Json> _ideas = [
    _idea(
      41,
      'Show the week as a strip of days',
      'A thin strip at the top of Today, one block for each day, so I can see how busy the week was.',
      report: _week,
      questions: 2,
    ),
    _idea(
      38,
      'Offer a quiet hour before bed',
      'After ten at night, keep every room under a volume I choose.',
      report: _quiet,
      days: 6,
      isStale: true,
    ),
    _idea(43, 'Read release notes aloud in the kitchen', 'When a release goes out, say its name.', state: 'digging'),
    _idea(44, 'Group screenshots by page', 'The folder has 300 pictures and no order.', state: 'new'),
    _idea(
      45,
      'Check every link once a week',
      'Tell me which pages point nowhere.',
      state: 'new',
      error: 'The Mac went to sleep while Claude was reading the site.',
    ),
    _idea(31, 'A menu for the menu bar clock', '', state: 'planned', goal: 'G3', days: 9),
    _idea(28, 'Fold long menus on phones', '', state: 'planned', goal: 'G5', days: 12),
    _idea(25, 'Play a sound when a goal finishes', '', state: 'shelved', days: 14),
    _idea(24, 'A page for each speaker', '', state: 'shelved', days: 15),
  ];

  static Json _idea(
    int number,
    String title,
    String detail, {
    String state = 'reported',
    List<Json>? report,
    int questions = 0,
    int days = 0,
    bool isStale = false,
    String? goal,
    String? error,
  }) {
    final at = clock.now().subtract(Duration(days: days, minutes: 50 - number)).toUtc();
    return {
      'ref': 'I$number',
      'title': title,
      'project': 'webapp',
      'state': state,
      'planning': false,
      'questions': questions,
      'goal': goal,
      'updated_at': at.toIso8601String(),
      'researching_since': state == 'digging' ? at.toIso8601String() : null,
      'detail': detail,
      'report': report == null ? null : _round(number, report, at, isStale: isStale),
      'error': error,
      'cut': <Object?>[],
    };
  }

  static Json _round(int id, List<Json> blocks, DateTime at, {bool isStale = false}) => {
    'id': id,
    'focus': '',
    'sha': '4f2c1d9',
    'web': false,
    'started_at': at.subtract(const Duration(minutes: 9)).toIso8601String(),
    'finished_at': at.toIso8601String(),
    'error': null,
    'source': 'owner',
    'behind': isStale ? 31 : 0,
    'stale': isStale,
    'stopped': false,
    'report': {'verdict': 'fits', 'why': 'The counts are saved.', 'blocks': blocks},
  };

  static const _week = <Json>[
    {'type': 'gist', 'text': 'The counts are already saved for each day. This is **one new strip** in `header.rs` and no new data.'},
    {'type': 'scorecard', 'fit': 'fits', 'size': 'm', 'risk': 'low'},
    {
      'type': 'question',
      'id': 'counts',
      'text': 'What should a day’s block count?',
      'choices': ['Finished tasks', 'Hours agents worked', 'Both, one above the other'],
    },
    {'type': 'question', 'id': 'where', 'text': 'Where does it go when Today is already full?', 'choices': <Object?>[]},
    {
      'type': 'compare',
      'lean': 'A strip in the page header',
      'options': [
        {
          'name': 'A strip in the page header',
          'pros': ['Always in view, on every page size'],
          'cons': ['Takes one line from the page'],
        },
        {
          'name': 'A card you can move',
          'pros': ['You choose where it goes'],
          'cons': ['Easy to push out of sight'],
        },
      ],
    },
    {
      'type': 'flow',
      'steps': [
        {'name': 'Finished tasks are counted each night'},
        {'name': 'The strip reads the last seven days', 'new': true},
        {'name': 'Choosing a day filters Today to it', 'new': true},
      ],
    },
    {
      'type': 'points',
      'title': 'Watch out',
      'items': [
        {
          'short': 'Days with no work look broken',
          'detail': 'Weekends would be empty blocks. The report suggests a thin line for a day off.',
        },
        {'short': 'The count changes at midnight'},
      ],
    },
    {
      'type': 'points',
      'title': 'What it could grow into',
      'items': [
        {'short': 'The same strip for each goal', 'detail': 'A goal’s page could show which days it moved.'},
      ],
    },
    {
      'type': 'code',
      'items': [
        {'what': 'Daily counts', 'file': 'crates/board/src/days.rs'},
        {'what': 'Today’s header', 'file': 'crates/app/src/today/header.rs'},
      ],
    },
  ];

  static const _quiet = <Json>[
    {'type': 'gist', 'text': 'One room can be capped, but a whole group can’t. Groups would need their own step.'},
    {'type': 'scorecard', 'fit': 'partly', 'size': 's', 'risk': 'medium'},
    {
      'type': 'flow',
      'steps': [
        {'name': 'Ten o’clock comes'},
        {'name': 'Rooms above the cap come down', 'new': true},
      ],
    },
  ];

  // What the Mac says

  /// The row an idea has in a list, as an event carries it.
  static Json _row(Json idea) => {
    for (final name in ['ref', 'title', 'project', 'state', 'planning', 'questions', 'goal', 'updated_at', 'researching_since'])
      name: idea[name],
  };

  void _keep(Json idea) => _mac.answers['$_base/ideas/${idea['ref']}'] = {...idea};
  void _keepList() => _mac.answers['$_base/ideas'] = {
    'items': [for (final idea in _ideas) _row(idea)],
    'total': _ideas.length,
    'next': null,
  };

  void _tell(Json idea, Json changes) {
    idea
      ..addAll(changes)
      ..['updated_at'] = clock.now().toUtc().toIso8601String();
    _keep(idea);
    _keepList();
    _mac.say('idea', {'idea': _row(idea)});
  }

  void _tellPlan(Json changes) {
    final plan = _plan = {...?_plan, ...changes};
    _mac.answers['$_base/goal-plans/${plan['id']}'] = plan;
    _listPlan(plan['goal'] == null ? plan : null);
    _mac.say('goal_plan', {'plan': plan});
  }

  void _listPlan(Json? plan) =>
      _mac.answers['$_base/goal-plans'] = {'items': [?plan], 'total': plan == null ? 0 : 1, 'next': null};

  void _tellGoal(Json changes) {
    final goal = _goal = {...?_goal, ...changes};
    _mac.answers['$_base/goals/$_goalNumber'] = goal;
    _mac.refuses.remove('$_base/goals/$_goalNumber');
    _mac.say('goal', {'goal': goal});
  }

  void _loseGoal() {
    _mac.refuses['$_base/goals/$_goalNumber'] = 'not_found';
    _mac.say('goal_gone', {'ref': _goalRef});
  }

  // What it does

  Json? _do(Route route, Asked asked) {
    final parts = asked.path.substring(Call.base.length + 1).split('/'), fields = asked.fields;
    if (parts.first == 'ideas' && parts.length > 2) {
      final idea = _ideas.where((idea) => idea['ref'] == parts[1]).firstOrNull;
      if (idea != null) _doWithIdea(idea, parts[2], fields);
      return null;
    }
    switch (route.path) {
      case '/ideas':
        final idea = _idea(46, fields['title']! as String, fields['detail'] as String? ?? '', state: 'new');
        _ideas.insert(0, idea..['project'] = fields['project']);
        _tell(idea, const {});
        return {'ok': true, 'ref': 'I46'};
      case '/phone/goal-plans':
        _start(fields['words']! as String, fields['project']! as String, runs: fields['run']! as bool);
        return {'ok': true, 'plan': _plan};
      case '/phone/goal-plans/:id/retry':
        final words = fields['words'] as String? ?? _plan!['words']! as String;
        _start(words, _plan!['project']! as String, runs: fields['run']! as bool);
        return {'ok': true, 'plan': _plan};
      case '/phone/goal-plans/:id/drop':
        _work?.cancel();
        _mac.answers.remove('$_base/goal-plans/$_planId');
        _listPlan(null);
        _mac.say('goal_plan_gone', {'id': _planId});
      case '/goals/:id/run' when parts[1] == '$_goalNumber':
        _tellGoal(switch (fields['at']) {
          'off' => {
            'state': 'ready',
            'start_at': null,
            'can': ['run', 'run_at', 'drop'],
          },
          final String at => {
            'start_at': at,
            'can': ['run', 'unschedule'],
          },
          _ => const {},
        });
        if (fields['at'] == null) _runGoal();
      case '/phone/goals/:id/drop':
        _loseGoal();
        return {'ok': true, 'words': _words, 'project': 'webapp'};
      case '/phone/goals/:id/replan':
        _loseGoal();
        _planId++;
        _goalNumber++;
        _start(_words, 'webapp', runs: false);
        return {'ok': true, 'plan': _plan};
      case '/phone/goals/:id/restore':
        _tellGoal(const {});
    }
    return null;
  }

  String get _words => _plan?['words'] as String? ?? 'Email people when an order ships.';

  void _doWithIdea(Json idea, String act, Json fields) {
    switch (act) {
      case 'answer':
        final round = idea['report']! as Json;
        final answers = {...?round['answers'] as Json?, fields['question']! as String: fields['answer']};
        _tell(idea, {
          'questions': (idea['questions']! as int) - 1,
          'report': {...round, 'answers': answers},
        });
      case 'dig':
        _tell(idea, {'state': 'digging', 'researching_since': clock.now().toUtc().toIso8601String(), 'error': null});
        _soon(() {
          if (idea['state'] != 'digging') return;
          _tell(idea, {
            'state': 'reported',
            'researching_since': null,
            'questions': 0,
            'report': _round(90, _quiet, clock.now().toUtc()),
          });
        });
      case 'stop':
        _tell(idea, {'state': idea['report'] == null ? 'new' : 'reported', 'researching_since': null});
      case 'plan':
        _tell(idea, {'planning': true});
        _soon(() {
          _makeGoal(idea['title']! as String, problems: const []);
          _tell(idea, {'planning': false, 'state': 'planned', 'goal': _goalRef});
        });
      case 'shelve':
        _tell(idea, {'state': 'shelved'});
      case 'drop':
        _ideas.remove(idea);
        _keepList();
        _mac.refuses['$_base/ideas/${idea['ref']}'] = 'not_found';
        _mac.say('idea_gone', {'ref': idea['ref']});
    }
  }

  void _soon(void Function() then) => Timer(pace * 2, then);

  void _start(String words, String project, {required bool runs}) {
    _work?.cancel();
    _tellPlan({
      'id': _planId,
      'words': words,
      'project': project,
      'created_at': clock.now().toUtc().toIso8601String(),
      'state': 'planning',
      'step': _planSteps.first,
      'error': null,
      'goal': null,
      'run': runs,
      'run_dropped': null,
      'cut': <Object?>[],
    });
    var step = 0;
    _work = Timer.periodic(pace, (work) {
      if (++step < _planSteps.length) return _tellPlan({'step': _planSteps[step]});
      work.cancel();
      _finish(runs: runs);
    });
  }

  void _finish({required bool runs}) {
    if (failsToPlan) {
      failsToPlan = false;
      return _tellPlan({
        'state': 'failed',
        'step': null,
        'run': false,
        'run_dropped': runs ? 'Planning stopped.' : null,
        'error': 'Claude couldn’t find where orders are kept in this project.',
      });
    }
    const problem = 'Two tasks change the same file at once: “Send the email” and “Write the email’s words”.';
    _makeGoal('Shipping emails', problems: [if (hasProblem) problem]);
    if (runs && !hasProblem) _runGoal();
    _tellPlan({
      'state': 'planned',
      'step': null,
      'goal': _goalRef,
      'run': runs && !hasProblem,
      'run_dropped': runs && hasProblem ? 'The plan check found a problem.' : null,
    });
    hasProblem = false;
  }

  void _runGoal() {
    _keepTasks(_goal!['name']! as String, isRunning: true);
    _tellGoal({
      'state': 'running',
      'start_at': null,
      'active': 2,
      'can': ['pause', 'stop'],
    });
  }

  static const _tasks = [
    (1, 'T41', 'Send the email when an order ships'),
    (1, 'T42', 'Write the email’s words'),
    (2, 'T43', 'Add the tracking link'),
    (3, 'T44', 'Let people turn the emails off'),
  ];

  void _makeGoal(String name, {required List<String> problems}) {
    _keepTasks(name);
    _tellGoal({
      'ref': _goalRef,
      'name': name,
      'project': _plan?['project'] ?? 'webapp',
      'tldr': 'An email goes out when an order ships, with a link to follow it.',
      'state': 'ready',
      'paused': false,
      'start_at': null,
      'total': _tasks.length,
      'done': 0,
      'active': 0,
      'queued': 0,
      'needs': 0,
      'failed': 0,
      'now': <Object?>[],
      'stuck': null,
      'stop': null,
      'finished_at': null,
      'updated_at': clock.now().toUtc().toIso8601String(),
      'outcome': 'Everyone who orders gets one email when it ships, and the link in it opens the tracking page.',
      'result': null,
      'waves': [
        for (final (wave, name, total) in [(1, 'The email', 2), (2, 'Tracking', 1), (3, 'Settings', 1)])
          {
            'wave': wave,
            'name': name,
            'state': 'waiting',
            'total': total,
            'done': 0,
            'failed': 0,
            'stop_after': wave == 1,
          },
      ],
      'plan_check': {'state': 'done', 'problems': problems},
      'attachments': 0,
      'needs_key': null,
      'can': [if (problems.isEmpty) ...['run', 'run_at'], 'drop', if (problems.isNotEmpty) 'replan'],
      'face_id': ['run'],
      'cut': <Object?>[],
    });
  }

  void _keepTasks(String name, {bool isRunning = false}) {
    final tasks = [
      for (final (wave, ref, title) in _tasks)
        {
          'ref': ref,
          'title': title,
          'project': 'webapp',
          'goal': {'ref': _goalRef, 'name': name},
          'wave': wave,
          'kind': 'agent',
          'status': isRunning && wave == 1 ? 'working' : 'planned',
          'failed': false,
          'lost': false,
          'stopped': false,
          'stop': null,
          'starting': false,
          'latest': null,
          'waiting': null,
          'start_at': null,
          'pr': null,
          'updated_at': clock.now().toUtc().toIso8601String(),
        },
    ];
    _mac.answers['$_base/tasks?goal=$_goalRef'] = {
      'items': tasks,
      'total': tasks.length,
      'next': null,
    };
    if (isRunning) {
      for (final task in tasks) {
        _mac.say('task', {'task': task});
      }
    }
  }
}
