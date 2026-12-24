import 'dart:async';

import 'package:clock/clock.dart';

import '../api/call.dart';
import '../connect/wire.dart';
import '../models/json.dart';
import 'fixtures.dart';
import 'mac.dart';

/// Ideas in every state, and prompts that get planned into goals and tasks, on a stand-in Mac. What's asked for happens
/// a moment later, as it does on a real one.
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

  /// By their numbers. The same words can have two: one for a goal and one for a task.
  final _plans = <int, Json>{};
  Json? _goal, _task;

  /// A goal that's planned again is another plan and another goal.
  var _planId = 7, _goalNumber = 9, _taskNumber = 46;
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

  void _tellPlan(int id, Json changes) {
    _plans[id] = {...?_plans[id], ...changes};
    // The other plan of the same words says how this one is doing.
    [id, ?(_plans[id]!['other'] as Json?)?['id'] as int?].forEach(_sayPlan);
    _listPlans();
  }

  void _sayPlan(int id) {
    final plan = _plans[id]!;
    if (plan['other'] case {'id': final int other}) plan['other'] = _asOther(other);
    _mac.answers['$_base/goal-plans/$id'] = plan;
    _mac.say('goal_plan', {'plan': plan});
    for (final made in [_goal, _task]) {
      if (made != null && made['plan'] is Json && (made['plan']! as Json)['id'] == id) made['plan'] = _madeFrom(id);
    }
  }

  Json? _asOther(int id) => switch (_plans[id]) {
    final plan? => {'id': id, 'as': plan['as'], 'state': plan['state'], 'ref': plan['goal'] ?? plan['task']},
    null => null,
  };

  Json _madeFrom(int id) => {
    for (final name in ['id', 'words', 'other', 'cut']) name: _plans[id]![name],
  };

  /// A plan leaves the list once it's a goal. A task outside goals has no other list to be in.
  void _listPlans() {
    final plans = [
      for (final plan in _plans.values)
        if (plan['goal'] == null) plan,
    ];
    _mac.answers['$_base/goal-plans'] = {'items': plans, 'total': plans.length, 'next': null};
  }

  void _losePlan(int id) {
    final other = (_plans.remove(id)?['other'] as Json?)?['id'] as int?;
    _mac.answers.remove('$_base/goal-plans/$id');
    _mac.refuses['$_base/goal-plans/$id'] = 'not_found';
    _mac.say('goal_plan_gone', {'id': id});
    if (other != null) _sayPlan(other);
    _listPlans();
  }

  /// Work began on what a plan became, so the other plan of its words goes, with what it became.
  void _settle(String? ref) {
    for (final MapEntry(key: id, value: plan) in {..._plans}.entries) {
      if ((plan['other'] as Json?)?['ref'] != ref || ref == null) continue;
      if (plan['goal'] != null) _loseGoal();
      if (plan['task'] != null) _loseTask();
      _losePlan(id);
    }
  }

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

  void _tellTask(Json changes) {
    final task = _task = {...?_task, ...changes, 'updated_at': clock.now().toUtc().toIso8601String()};
    _mac.answers['$_base/tasks/$_taskNumber'] = task;
    _mac.refuses.remove('$_base/tasks/$_taskNumber');
    final row = {for (final name in _rowOfTask) name: task[name]};
    _mac.say('task', {'task': row});
    for (final MapEntry(key: id, value: plan) in {..._plans}.entries) {
      if (plan['task'] == task['ref']) _tellPlan(id, {'row': row});
    }
  }

  static const _rowOfTask = [
    'ref', 'title', 'project', 'goal', 'wave', 'kind', 'status', 'failed', 'lost', 'stopped', 'stop', 'starting', //
    'group', 'latest', 'waiting', 'start_at', 'pr', 'updated_at',
  ];

  void _loseTask() {
    _mac.answers.remove('$_base/tasks/$_taskNumber');
    _mac.refuses['$_base/tasks/$_taskNumber'] = 'not_found';
    _mac.say('task_gone', {'ref': 'T$_taskNumber'});
    _task = null;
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
        if (_plans.containsKey(_planId)) _nextPlan();
        _start(
          fields['words']! as String,
          fields['project']! as String,
          runs: fields['run']! as bool,
          kind: fields['as'] as String? ?? 'goal',
          attached: [..._copies(fields['copy']), ..._received(fields['files'])],
        );
        return {'ok': true, 'plan': _plans[_planId]};
      case '/phone/goal-plans/:id/plan-as':
        final first = int.parse(parts[2]), plan = _plans[first]!;
        _nextPlan();
        _plans[first]!['other'] = {'id': _planId};
        _start(
          plan['words']! as String,
          plan['project']! as String,
          runs: false,
          kind: fields['as']! as String,
          other: first,
          attached: _attached['plan:$first'],
        );
        return {'ok': true, 'plan': _plans[_planId]};
      case '/phone/goal-plans/:id/retry':
        final plan = _plans[_planId]!;
        _start(
          (fields['words'] ?? plan['words'])! as String,
          plan['project']! as String,
          runs: fields['run']! as bool,
          kind: plan['as']! as String,
          attached: _attached['plan:$_planId'],
        );
        return {'ok': true, 'plan': _plans[_planId]};
      case '/phone/goal-plans/:id/drop':
        _work?.cancel();
        _losePlan(int.parse(parts[2]));
      case '/phone/tasks/:id/edit' when parts[2] == '$_taskNumber':
        final removed = [...?fields['remove'] as List?];
        final attached = [
          for (final one in _attached['T$_taskNumber']!)
            if (!removed.contains(one['id'])) one,
          ..._received(fields['files']),
        ];
        _tellTask({
          'attachments': _attach('T$_taskNumber', attached),
          for (final name in ['title', 'detail', 'done_when', 'project'])
            if (fields[name] case final String text) name: text,
        });
      case '/phone/tasks/:id/drop' when parts[2] == '$_taskNumber':
        for (final MapEntry(key: id, value: plan) in {..._plans}.entries) {
          if (plan['task'] != null) _losePlan(id);
        }
        _loseTask();
      case '/tasks/:id/start' when parts[1] == '$_taskNumber':
        _settle('T$_taskNumber');
        _runTask();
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
        final words = _words;
        _loseGoal();
        _nextPlan();
        _start(words, 'webapp', runs: false, kind: 'goal');
        return {'ok': true, 'plan': _plans[_planId]};
      case '/phone/goals/:id/restore':
        _tellGoal(const {});
    }
    return null;
  }

  String get _words => _plans.values.lastOrNull?['words'] as String? ?? 'Email people when an order ships.';

  void _nextPlan() {
    _planId++;
    while (_plans.values.any((plan) => plan['goal'] == _goalRef)) {
      _goalNumber++;
    }
    if (_task != null && _plans.values.any((plan) => plan['task'] == 'T$_taskNumber')) _taskNumber++;
  }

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

  /// What goes with a plan or a task, by `plan:7` or its ref.
  final _attached = <String, List<Json>>{};
  var _attachments = 900;

  /// Tells how many it has now.
  int _attach(String of, List<Json> all) {
    _attached[of] = all;
    _mac.answers['$_base/attachments?of=$of'] = {'items': all, 'total': all.length, 'next': null};
    return all.length;
  }

  Json _attachment(String name, Answer? file) {
    final id = ++_attachments, path = '/tasks/files/$id';
    if (file != null) _mac.files[path] = file;
    final at = clock.now().toUtc().toIso8601String();
    return {'id': id, 'kind': 'other', 'title': name, 'at': at, 'ref': null, 'url': null, 'file': path};
  }

  List<Json> _received(Object? files) => [
    for (final id in [...?files as List?])
      if (_mac.received[id] case (:final name, :final answer)?) _attachment(name, answer),
  ];

  List<Json> _again(Iterable<Json> all) => [
    for (final one in all) _attachment(one['title']! as String, _mac.files[one['file']]),
  ];

  List<Json> _copies(Object? copy) => _again([
    for (final id in [...?copy as List?])
      ?_attached.values.expand((all) => all).where((one) => one['id'] == id).firstOrNull,
  ]);

  void _start(
    String words,
    String project, {
    required bool runs,
    required String kind,
    int? other,
    List<Json>? attached,
  }) {
    _work?.cancel();
    final id = _planId;
    _mac.refuses.remove('$_base/goal-plans/$id');
    _tellPlan(id, {
      'id': id,
      'words': words,
      'project': project,
      'created_at': clock.now().toUtc().toIso8601String(),
      'state': 'planning',
      'step': _planSteps.first,
      'error': null,
      'goal': null,
      'run': runs,
      'run_dropped': null,
      'as': kind,
      'task': null,
      'row': null,
      'attachments': _attach('plan:$id', attached ?? const []),
      'other': switch (other) {
        final other? => {'id': other},
        null => _plans[id]?['other'],
      },
      'cut': <Object?>[],
    });
    var step = 0;
    _work = Timer.periodic(pace, (work) {
      if (++step < _planSteps.length) return _tellPlan(id, {'step': _planSteps[step]});
      work.cancel();
      _finish(id, runs: runs, isTask: kind == 'task');
    });
  }

  void _finish(int id, {required bool runs, required bool isTask}) {
    if (failsToPlan) {
      failsToPlan = false;
      return _tellPlan(id, {
        'state': 'failed',
        'step': null,
        'run': false,
        'run_dropped': runs ? 'Planning stopped.' : null,
        'error': 'Claude couldn’t find where orders are kept in this project.',
      });
    }
    if (isTask) return _makeTask(id, runs: runs);
    const problem = 'Two tasks change the same file at once: “Send the email” and “Write the email’s words”.';
    _makeGoal('Shipping emails', problems: [if (hasProblem) problem], plan: id);
    if (runs && !hasProblem) _runGoal();
    _tellPlan(id, {
      'state': 'planned',
      'step': null,
      'goal': _goalRef,
      'run': runs && !hasProblem,
      'run_dropped': runs && hasProblem ? 'The plan check found a problem.' : null,
    });
    hasProblem = false;
  }

  void _makeTask(int id, {required bool runs}) {
    _task = {
      'ref': 'T$_taskNumber',
      'title': 'Email a tracking link when an order ships',
      'project': _plans[id]!['project'],
      'goal': null,
      'wave': null,
      'kind': 'agent',
      'status': 'planned',
      'failed': false,
      'lost': false,
      'stopped': false,
      'stop': null,
      'starting': false,
      'group': 'waiting',
      'latest': null,
      'waiting': null,
      'start_at': null,
      'pr': null,
      'detail': 'Send it from the job that marks an order shipped.',
      'done_when': 'Marking an order shipped sends one email with a working link.',
      'result': null,
      'started_at': null,
      'finished_at': null,
      'attachments': _attach('T$_taskNumber', _again(_attached['plan:$id']!)),
      'plan': _madeFrom(id),
      'est_min': 40,
      'needs_key': null,
      'can': ['start', 'start_at', 'edit', 'drop'],
      'face_id': ['start', 'start_at'],
      'cut': <Object?>[],
    };
    _plans[id]!.addAll({'state': 'planned', 'step': null, 'task': 'T$_taskNumber', 'run': runs});
    _tellTask(const {});
    if (runs) _runTask();
  }

  void _runTask() => _tellTask({
    'status': 'working',
    'group': 'working',
    'started_at': clock.now().toUtc().toIso8601String(),
    'can': ['stop'],
  });

  void _runGoal() {
    _settle(_goalRef);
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

  void _makeGoal(String name, {required List<String> problems, int? plan}) {
    _keepTasks(name);
    _tellGoal({
      'ref': _goalRef,
      'name': name,
      'project': _plans[plan]?['project'] ?? 'webapp',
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
      'plan': plan == null ? null : _madeFrom(plan),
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
