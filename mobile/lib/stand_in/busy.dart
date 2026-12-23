import 'dart:async';
import 'dart:math';

import 'package:clock/clock.dart';

import '../api/call.dart';
import '../models/json.dart';
import 'fixtures.dart';
import 'mac.dart';

typedef _Wave = ({String name, bool stops});

/// Many goals and tasks in every state on a stand-in Mac, one goal of a hundred, and a backlog. Lists are filtered and
/// paged as a real Mac's are, and what's asked for happens a moment later.
class Busy {
  Busy(this._mac, {this.pace = const Duration(seconds: 2), this.asksToStop = false, this.isFlooded = false}) {
    final before = _mac.does;
    _mac
      ..busy = this
      ..tells = _tell
      ..does = (route, asked) => _do(route, asked) ?? before?.call(route, asked);
    _fill();
  }

  final StandInMac _mac;

  /// How long a start takes.
  final Duration pace;

  /// Midna asks before it closes a working agent's terminal, and the owner says no a while later.
  final bool asksToStop;

  /// More waits on the owner than a page holds, and what its goals wait for comes last.
  final bool isFlooded;

  static const _base = '${Call.base}/phone', _onlyOnItsPage = {
    'detail', 'result', 'started_at', 'finished_at', 'attachments', 'needs_key', 'can', 'face_id', 'cut', //
  };

  final _goals = <String, ({Json about, List<_Wave> waves})>{};
  final _tasks = <String, Json>{};
  final _issues = <String, Json>{};
  final _history = <String, List<Json>>{};
  final _attached = <String, List<Json>>{};
  var _next = 0;

  static String _ago(int minutes) => clock.now().subtract(Duration(minutes: minutes)).toUtc().toIso8601String();

  // What there is

  void _fill() {
    _goal('G330', 'A new studio site', 'studio-site', const [
      ('Ground', false), ('Words', false), ('Pages', false), ('Forms', false), ('Search', false), ('Speed', true),
      ('Photos', false), ('Maps', false), ('News', false), ('Print', false), //
    ], tldr: 'One place to see every project the studio has built.', outcome: _long, attachments: 2);
    for (var wave = 1; wave <= 6; wave++) {
      for (var n = 1; n <= (wave == 6 ? 9 : 8); n++) {
        _task('G330', wave, '${_steps[n - 1]} for ${_parts[wave - 1]}', 'done', latest: 'Merged.', ago: 900 - wave * 60 - n);
      }
    }
    _task('G330', 7, 'Photos for Riverside Library', 'needs',
      latest: 'Which photo should lead the Riverside Library page?', key: 'k_Riverside1');
    _task('G330', 7, 'Photos for Eastgate School', 'done', failed: true, latest: 'The folder for this school is empty.');
    _task('G330', 7, 'Photos for Town Baths', 'needs', lost: true, latest: 'Its terminal closed after 6 of 11 photos.');
    for (final place in ['Mill Row', 'Harbour Hall', 'North Pier', 'Station Yard']) {
      _task('G330', 7, 'Photos for $place', 'working', latest: 'Cropping 4 of 9 photos.', ago: 4 + _next % 5);
    }
    for (final place in ['Chapel Lane', 'City Archive', 'Rose Court', 'Quay House', 'Old Dairy', 'The Forum']) {
      _task('G330', 7, 'Photos for $place', 'done', latest: 'Merged.', ago: 60 + _next % 50);
    }
    _task('G330', 7, 'Alt text for every photo', 'planned', waiting: 'Waits for Photos for Riverside Library.');
    for (final (wave, count) in [(8, 13), (9, 12), (10, 12)]) {
      for (var n = 1; n <= count; n++) {
        _task('G330', wave, '${_steps[n % _steps.length]} for ${_wavesOf[wave - 8]} $n', 'planned', waiting: 'Waits for wave ${wave - 1}.');
      }
    }

    _goal('G298', 'Releases you can trace', 'taskboard', const [('Find the tags', false), ('Show them', false)],
      tldr: 'Every release says which pull requests are in it.', outcome: 'Each past release opens to what shipped in it.');
    for (final title in ['Read the tags of a project', 'Match a tag to its release', 'Keep the tag with the release']) {
      _task('G298', 1, title, 'done', latest: 'Merged.', ago: 300);
    }
    _task('G298', 2, 'Link each release to its real tag', 'done',
      failed: true, latest: 'Six old releases have no tag to link to.', pr: _pr(1379, 'Link releases to their tags', 'fail'));
    for (final title in ['List the pull requests in a release', 'Say when a release has no tag', 'Check every past release']) {
      _task('G298', 2, title, 'planned', waiting: 'After Link each release to its real tag');
    }

    _goal('G393', 'Roon remote', 'roon-bridge', const [('The bridge', false), ('The phone', false)],
      tldr: 'Music in every room, from the phone.', outcome: 'A room’s music and volume can be changed from the phone.', attachments: 1);
    for (final title in ['Find the player on the network', 'Keep the connection up', 'List every room']) {
      _task('G393', 1, title, 'done', latest: 'Merged.', ago: 200);
    }
    _task('G393', 1, 'Draw the volume dial', 'working',
      ref: 'T3119', latest: 'The dial turns with **one finger**. Checking it with VoiceOver now.', ago: 24,
      detail: _dial, pr: _pr(88, 'Volume dial for each room', 'pending'), attachments: 1);
    for (final title in ['Show what’s playing', 'Skip and pause', 'Pick a room']) {
      _task('G393', 2, title, 'planned', waiting: 'Waits for wave 1.');
    }

    _goal('G401', 'Calmer notifications', 'taskboard', const [('One wave', false)],
      state: 'ready', tldr: 'One notification for everything that waits.', outcome: 'Ten things that wait make one notification.');
    for (final title in ['Group what waits', 'Choose a quiet hour', 'Say it once']) {
      _task('G401', 1, title, 'planned');
    }
    _goal('G402', 'A darker night', 'studio-site', const [('One wave', false)],
      state: 'ready', at: _at(17), tldr: 'The site follows the phone’s light or dark look.');
    _task('G402', 1, 'Colours for the night', 'planned');
    for (var n = 0; n < 9; n++) {
      final ref = 'G${280 - n}';
      _goal(ref, '${_steps[n]} in one place', n.isEven ? 'taskboard' : 'studio-site', const [('One wave', false)],
        state: 'finished', result: '**It’s in one place now**, and the old ones are gone:\n- `old/list.dart`\n- `old/row.dart`', ago: 1500 * (n + 1));
      _task(ref, 1, '${_steps[n]} moved', 'done', latest: 'Merged.', ago: 1500 * (n + 1));
    }

    _task(null, null, 'Fix the footer links', 'planned', ref: 'T3140', project: 'studio-site', detail: 'Two of them go nowhere. T3142 came across them, and G393 needs one.');
    _task(null, null, 'Update the price list', 'queued', ref: 'T3141', project: 'studio-site', waiting: 'Starts at 5:00 PM.', at: _at(17));
    _task(null, null, 'Shrink the hero picture', 'done',
      ref: 'T3142', project: 'studio-site', failed: true, latest: 'The picture’s file is missing.', ago: 40);
    _task(null, null, 'Sort the news by date', 'done', ref: 'T3130', project: 'studio-site', latest: 'Merged.', ago: 90);

    const kinds = ['bug', 'gap', 'follow', 'clean'];
    for (final (n, title) in _found.indexed) {
      final ref = 'B${3150 - n}';
      _issues[ref] = {
        'ref': ref,
        'kind': kinds[n % 4],
        'title': title,
        'project': n % 3 == 0 ? 'studio-site' : 'taskboard',
        'goal': n % 5 == 0 ? {'ref': 'G298', 'name': 'Releases you can trace'} : null,
        'created_at': _ago(700 * (n + 1)),
        'state': 'open',
        'detail': '$title. It was seen on both Macs, and it comes back after a restart.',
        'said': n == 0 ? 'Error: no such column: tag' : null,
        'how': null,
        'cut': <Object?>[],
      };
    }
    _mac.answers['$_base/projects'] = _page([
      for (final name in ['studio-site', 'taskboard', 'roon-bridge']) {'name': name, 'can_run': true, 'releases': true},
    ], const {});
    _askAboutPhoto();
  }

  /// What the task that waits asks, and the one that failed.
  void _askAboutPhoto() {
    const text = 'Which photo should lead the Riverside Library page?';
    final needs = _mac.fixtures.reads.firstWhere((read) => read.route == '/phone/needs').answer!;
    final items = listOf(needs['items'], (item) => item), task = _tasks.values.firstWhere((task) => task['needs_key'] != null);
    final question = {
      ...items.firstWhere((item) => item['ref'] == 'T12'),
      'key': task['needs_key'],
      'ref': task['ref'],
      'title': task['title'],
      'project': task['project'],
      'goal': task['goal'],
      'wave': task['wave'],
      'text': text,
      'background': 'Both are sharp enough for the top of the page.',
      'put_off_id': 'task:${task['ref']}',
      'at': _ago(12),
      'ask': {
        'picker': false,
        'questions': [
          {
            'question': text,
            'header': 'Photo',
            'multi': false,
            'options': [
              {'label': 'The reading room', 'description': 'Light and people'},
              {'label': 'The front door', 'description': 'What you see from the street'},
            ],
          },
        ],
      },
    };
    final failed = _tasks.values.firstWhere((task) => task['failed'] == true && _tasksOf('G298').contains(task));
    final trouble = {
      ...items.firstWhere((item) => item['kind'] == 'failed'),
      'key': 'k_failed_${failed['ref']}',
      for (final name in ['ref', 'title', 'project', 'goal', 'wave']) name: failed[name],
      'text': failed['latest'],
      'put_off_id': 'task:${failed['ref']}',
      'at': failed['updated_at'],
    };
    final others = [
      if (isFlooded)
        for (var n = 1; n <= 35; n++)
          {
            ...items.firstWhere((item) => item['ref'] == 'T12'),
            'key': 'k_other_$n',
            'ref': 'T${4000 + n}',
            'title': '${_steps[n % _steps.length]} for page $n',
            'goal': null,
            'wave': null,
            'put_off_id': 'task:T${4000 + n}',
          },
    ];
    final all = [...items, ...others, question, trouble];
    _mac.answers['$_base/needs'] = {...needs, 'items': all, 'total': all.length};
  }

  static String _at(int hour) {
    final now = clock.now(), day = DateTime(now.year, now.month, now.day + (now.hour < hour ? 0 : 1), hour);
    return day.toIso8601String().substring(0, 16);
  }

  static Json _pr(int number, String title, String checks) => {
    'num': number,
    'url': 'https://github.com/example/webapp/pull/$number',
    'title': title,
    'checks': checks,
    'review': null,
    'label': checks == 'fail' ? 'Checks failing' : 'Checks running',
    'failing': [if (checks == 'fail') 'tests'],
  };

  void _goal(
    String ref,
    String name,
    String project,
    List<(String, bool)> waves, {
    String state = 'running',
    String? tldr,
    String? outcome,
    String? result,
    String? at,
    int attachments = 0,
    int ago = 5,
  }) {
    _goals[ref] = (
      about: {
        'ref': ref,
        'name': name,
        'project': project,
        'tldr': tldr,
        'state': state,
        'paused': false,
        'start_at': at,
        'finished_at': state == 'finished' ? _ago(ago) : null,
        'updated_at': _ago(ago),
        'outcome': outcome,
        'result': result,
        'plan_check': {'state': 'done', 'problems': <Object?>[]},
        'attachments': attachments,
        'needs_key': null,
        'cut': <Object?>[],
      },
      waves: [for (final (name, stops) in waves) (name: name, stops: stops)],
    );
    _attach(ref, attachments);
  }

  void _attach(String ref, int count) => _attached[ref] = [
    for (var n = 0; n < count; n++)
      {
        'id': ++_next + 500,
        'kind': n == 0 ? 'design' : 'evidence',
        'title': n == 0 ? 'Volume dial' : 'Checkout with a card',
        'at': _ago(3000 + n),
        'ref': ref,
        'url': n == 0 ? 'https://claude.ai/artifact/example' : null,
        'file': n == 0 ? null : '/tasks/files/12',
      },
  ];

  void _task(
    String? goal,
    int? wave,
    String title,
    String status, {
    String? ref,
    String? project,
    bool failed = false,
    bool lost = false,
    String? latest,
    String? waiting,
    String? key,
    String? detail,
    String? at,
    Json? pr,
    int attachments = 0,
    int ago = 10,
  }) {
    final id = ref ?? 'T${2000 + ++_next}', about = _goals[goal]?.about;
    final isDone = status == 'done' && !failed;
    _tasks[id] = {
      'ref': id,
      'title': title,
      'project': project ?? about!['project'],
      'goal': about == null ? null : {'ref': goal, 'name': about['name']},
      'wave': wave,
      'kind': 'agent',
      'status': status,
      'failed': failed,
      'lost': lost,
      'stopped': false,
      'stop': null,
      'starting': false,
      'latest': latest,
      'waiting': waiting,
      'start_at': at,
      'pr': pr,
      'updated_at': _ago(ago),
      'detail': detail ?? '$title. Keep what works today as it is.',
      'result': isDone ? '$title is done and merged.' : null,
      'started_at': const {'planned', 'queued'}.contains(status) ? null : _ago(ago + 25),
      'finished_at': status == 'done' ? _ago(ago) : null,
      'attachments': attachments,
      'needs_key': key,
      'cut': <Object?>[],
    };
    _attach(id, attachments);
    _history[id] = [
      for (var n = 0; n <= (ref == 'T3119' ? 14 : 1); n++)
        {
          'id': 9000 + _next * 20 + n,
          'at': _ago(ago + 30 - n),
          'who': n == 0 ? 'You' : 'Claude',
          'text': switch (n) {
            0 => 'Started it.',
            14 => _marked,
            _ => 'Step $n: read the code and changed one more part of it.',
          },
        },
    ];
  }

  // What it says

  static String _groupOf(Json task) => switch (task) {
    {'failed': true} || {'lost': true} || {'stopped': true} => 'stuck',
    {'status': 'needs'} => 'needs',
    {'status': 'working'} || {'starting': true} => 'working',
    {'status': 'done'} => 'done',
    _ => 'waiting',
  };

  static List<String> _canWith(Json task) => switch (task) {
    {'failed': true} => ['try_again'],
    {'lost': true} || {'stopped': true} => ['resume', 'try_again'],
    {'status': 'needs'} || {'status': 'working'} || {'starting': true} => ['stop'],
    {'start_at': String()} => ['start', 'start_at', 'unschedule'],
    {'status': 'planned', 'goal': null} => ['start', 'start_at'],
    _ => const [],
  };

  Json _taskPage(Json task) => {
    ...task,
    'group': _groupOf(task),
    'can': _canWith(task),
    'face_id': [for (final can in _canWith(task)) if (!const {'stop', 'unschedule'}.contains(can)) can],
  };

  static Json _row(Json page) => {...page}..removeWhere((name, _) => _onlyOnItsPage.contains(name));

  static Json _countsOf(Iterable<Json> tasks) => {
    for (final group in ['needs', 'stuck', 'working', 'waiting', 'done'])
      group: tasks.where((task) => _groupOf(task) == group).length,
  };

  Iterable<Json> _tasksOf(String goal) => _tasks.values.where((task) => (task['goal'] as Json?)?['ref'] == goal);

  Json _goalPage(String ref) {
    final (:about, :waves) = _goals[ref]!;
    final tasks = [..._tasksOf(ref)], counts = _countsOf(tasks);
    int count(String group) => counts[group]! as int;
    final stuck = tasks.where((task) => _groupOf(task) == 'stuck').firstOrNull;
    final state = about['state']! as String, can = switch (state) {
      'ready' => [if (about['start_at'] != null) 'unschedule', 'run', 'run_at', 'drop'],
      'running' => [about['paused'] == true ? 'unpause' : 'pause', if (stuck != null) 'restart', if (count('working') + count('needs') > 0) 'stop'],
      _ => const <String>[],
    };
    return {
      ...about,
      'total': tasks.length,
      'done': count('done'),
      'active': count('working'),
      'queued': 0,
      'needs': count('needs'),
      'failed': tasks.where((task) => task['failed'] == true).length,
      'counts': counts,
      'now': [
        for (final task in tasks)
          if (const {'needs', 'working'}.contains(_groupOf(task))) {'ref': task['ref'], 'title': task['title'], 'status': task['status']},
      ].take(3).toList(),
      'stuck': stuck?['latest'],
      'stop': _stopOf(tasks),
      'waves': [
        for (final (place, wave) in waves.indexed)
          if ([for (final task in tasks) if (task['wave'] == place + 1) task] case final mine)
            {
              'wave': place + 1,
              'name': wave.name,
              'state': switch (_countsOf(mine)) {
                {'done': final int done} when done == mine.length => 'done',
                {'waiting': final int waiting} when waiting == mine.length => 'waiting',
                _ => 'running',
              },
              'total': mine.length,
              'done': _countsOf(mine)['done'],
              'failed': mine.where((task) => task['failed'] == true).length,
              'stop_after': wave.stops,
              'counts': _countsOf(mine),
            },
      ],
      'can': can,
      'face_id': [for (final one in can) if (const {'run', 'run_at', 'restart', 'unpause'}.contains(one)) one],
    };
  }

  static const _asked = {
    'asking': true,
    'words': 'Midna is asking on your Mac whether to close its terminal. It keeps working until you approve there.',
  };

  static const _denied = {'asking': false, 'words': 'Not stopped. You said no in Midna.'};

  static Json? _stopOf(List<Json> tasks) {
    final all = [for (final task in tasks) ?task['stop'] as Json?], asked = all.where((stop) => stop['asking']! as bool).length;
    if (all.isEmpty) return null;
    if (asked == 0) return {'asking': false, 'words': '${all.length == 1 ? '1 task' : '${all.length} tasks'} not stopped. You said no in Midna.'};
    final (terminals, agents) = asked == 1 ? ('1 terminal', 'Its agent keeps') : ('$asked terminals', 'Their agents keep');
    return {'asking': true, 'words': 'Midna is asking on your Mac whether to close $terminals. $agents working until you approve there.'};
  }

  Json _goalRow(String ref) => _goalPage(ref)
    ..removeWhere((name, _) => const {'outcome', 'result', 'waves', 'plan_check', 'attachments', 'needs_key', 'can', 'face_id', 'cut'}.contains(name));

  static Json _page(List<Json> all, Map<String, String> query) {
    final from = int.tryParse(query['cursor']?.substring(2) ?? '') ?? 0, limit = int.tryParse(query['limit'] ?? '') ?? 30;
    final end = min(from + limit, all.length);
    return {'items': all.sublist(min(from, end), end), 'total': all.length, 'next': end < all.length ? 'c_$end' : null};
  }

  static bool _has(Json thing, String words) {
    final text = '${thing['ref']} ${thing['title'] ?? thing['name']}'.toLowerCase();
    return words.toLowerCase().split(RegExp(r'\s+')).every(text.contains);
  }

  Json? _tell(Route route, String target) {
    final query = queryOf(target), number = pathOf(target).split('/').last;
    bool fits(Json thing) => query['project'] == null || thing['project'] == query['project'];
    switch (route.path) {
      case '/phone/goals':
        return _page([
          for (final MapEntry(key: ref, value: goal) in _goals.entries)
            if (goal.about['state'] == query['state'] && fits(goal.about)) _goalRow(ref),
        ], query);
      case '/phone/goals/:id':
        return _goals.containsKey('G$number') ? _goalPage('G$number') : null;
      case '/phone/tasks':
        final groups = query['group']?.split(','), wave = query['wave'], words = query['q'];
        return _page([
          for (final task in _tasks.values)
            if (((task['goal'] as Json?)?['ref'] ?? 'none') == query['goal'] &&
                fits(task) &&
                (groups == null || groups.contains(_groupOf(task))) &&
                (wave == null || '${task['wave']}' == wave) &&
                (words == null || _has(task, words)) &&
                (query['state'] == null || _stateOf(task) == query['state']))
              _row(_taskPage(task)),
        ], query);
      case '/phone/tasks/:id':
        return switch (_tasks['T$number']) {
          final task? => _taskPage(task),
          null => null,
        };
      case '/phone/needs' when query['later'] == null:
        return _page(listOf(_mac.answers['$_base/needs']!['items'], (item) => item), query);
      case '/phone/history':
        return _page([...?_history[query['of']]?.reversed], query);
      case '/phone/attachments':
        return _page([...?_attached[query['of']]], query);
      case '/phone/backlog':
        return _page([
          for (final issue in _issues.values)
            if (issue['state'] == 'open' && fits(issue) && (query['kind'] == null || issue['kind'] == query['kind']))
              _issueRow(issue),
        ], query);
      case '/phone/backlog/:id':
        return _issues['B$number'];
      case '/search':
        return {'project': null, 'hits': _find(query['q']!, query['kind']!).take(int.parse(query['limit'] ?? '30')).toList()};
    }
    return null;
  }

  static String _stateOf(Json task) => task['starting'] == true || task['status'] == 'working' ? 'running' : task['status']! as String;

  static Json _issueRow(Json issue) =>
      {...issue}..removeWhere((name, _) => const {'state', 'detail', 'said', 'how', 'cut'}.contains(name));

  Iterable<Json> _find(String words, String kind) sync* {
    final all = switch (kind) {
      'goal' => [for (final goal in _goals.values) {...goal.about, 'title': goal.about['name'], 'goal': null}],
      'task' => [
        for (final task in _tasks.values)
          {
            ...task,
            'state': switch (_groupOf(task)) {
              'stuck' => 'failed',
              'needs' => 'needs',
              'working' => 'running',
              'done' => 'done',
              _ => task['status'],
            },
          },
      ],
      'issue' => [for (final issue in _issues.values) {...issue, 'issue_kind': issue['kind']}],
      _ => listOf(_mac.answers['$_base/ideas']?['items'], (idea) => idea),
    };
    for (final one in all) {
      if (!_has(one, words)) continue;
      final ref = one['ref']! as String, goal = one['goal'] as Json?;
      yield {
        'kind': kind,
        'id': int.parse(ref.substring(1)),
        'ref': ref,
        'title': one['title'],
        'state': one['state'],
        'project': one['project'],
        'goal': goal == null ? null : {...goal, 'id': int.parse((goal['ref']! as String).substring(1))},
        'issue_kind': ?one['issue_kind'],
        'score': 1,
      };
    }
  }

  // What it does

  /// Changes a task and says so, as the Mac does.
  void change(String ref, Json fields) {
    final task = _tasks[ref]!;
    task.addAll({...fields, 'updated_at': _ago(0)});
    _mac.say('task', {'task': _row(_taskPage(task))});
    if (task['goal'] case {'ref': final String goal}) _sayGoal(goal);
  }

  /// The first task a goal has in a group.
  String first(String goal, String group) => _tasksOf(goal).firstWhere((task) => _groupOf(task) == group)['ref']! as String;

  void _sayGoal(String ref) => _mac.say('goal', {'goal': _goalRow(ref)});

  void _changeGoal(String ref, Json fields) {
    _goals[ref]!.about.addAll({...fields, 'updated_at': _ago(0)});
    _sayGoal(ref);
  }

  void _start(String ref) {
    change(ref, {
      'status': 'queued', 'starting': true, 'failed': false, 'lost': false, 'stopped': false, 'stop': null, //
      'waiting': null, 'start_at': null, 'latest': null, 'finished_at': null, 'needs_key': null,
    });
    Timer(pace, () => change(ref, {'status': 'working', 'starting': false, 'started_at': _ago(0), 'latest': 'Reading the code.'}));
  }

  Json? _do(Route route, Asked asked) {
    final parts = asked.path.substring(Call.base.length + 1).split('/'), fields = asked.fields;
    final number = parts.lastWhere((part) => int.tryParse(part) != null, orElse: () => '');
    final goal = 'G$number', task = 'T$number', issue = 'B$number';
    switch (route.path) {
      case '/goals/:id' when _goals.containsKey(goal):
        _changeGoal(goal, {'paused': fields['paused']});
      case '/goals/:id/run' when _goals.containsKey(goal):
        switch (fields['at']) {
          case 'off':
            _changeGoal(goal, {'start_at': null});
          case final String at:
            _changeGoal(goal, {'start_at': at});
          default:
            _changeGoal(goal, {'state': 'running', 'start_at': null});
            _tasksOf(goal).where((task) => task['wave'] == 1).map((task) => task['ref']! as String).toList().forEach(_start);
        }
      case '/goals/:id/restart' when _goals.containsKey(goal):
        final stuck = [for (final task in _tasksOf(goal)) if (_groupOf(task) == 'stuck') task['ref']! as String];
        stuck.forEach(_start);
        return {'ok': true, 'restarted_now': stuck.length};
      case '/phone/goals/:id/drop' when _goals.containsKey(goal):
        final about = _goals[goal]!.about;
        about['state'] = 'dropped';
        _mac.say('goal_gone', {'ref': goal});
        return {'ok': true, 'words': about['tldr'], 'project': about['project']};
      case '/phone/goals/:id/restore' when _goals.containsKey(goal):
        _changeGoal(goal, {'state': 'ready'});
      case '/tasks/stop':
        final refs = textsOf(fields['refs']), goals = [...refs.where(_goals.containsKey)];
        final tasks = [
          ...refs.where(_tasks.containsKey),
          for (final goal in goals)
            for (final task in _tasksOf(goal))
              if (_groupOf(task) == 'working') task['ref']! as String,
        ];
        if (tasks.isEmpty && goals.isEmpty) return null;
        for (final task in tasks) {
          final isAsked = asksToStop && _tasks[task]!['status'] == 'working';
          change(task, isAsked ? {'stop': _asked} : {'status': 'queued', 'stopped': true, 'starting': false, 'stop': null, 'latest': 'You stopped it.'});
          if (isAsked) {
            Timer(pace * 5, () {
              if (_tasks[task]!['stop'] == _asked) change(task, {'stop': _denied});
            });
          }
        }
        for (final goal in goals) {
          _changeGoal(goal, {'paused': true});
        }
        return {'ok': true, 'tasks': tasks, 'paused': goals};
      case '/tasks/:id/start' when _tasks.containsKey(task):
        switch (fields['at']) {
          case 'off':
            change(task, {'status': 'planned', 'start_at': null, 'waiting': null});
          case final String at:
            change(task, {'status': 'queued', 'start_at': at, 'waiting': 'Starts later.'});
          default:
            _start(task);
        }
      case '/tasks/:id/resume' || '/tasks/:id/requeue' when _tasks.containsKey(task):
        _start(task);
      case '/tasks/:id/answer' when _tasks.containsKey(task):
        change(task, {'status': 'working', 'needs_key': null, 'latest': 'Carrying on with your answer.'});
      case '/backlog/:id/drop' when _issues.containsKey(issue):
        _issues[issue]!.addAll({'state': 'drop', 'how': 'You dropped it.'});
        _mac.say('issue_gone', {'ref': issue});
      case '/backlog/:id/reopen' when _issues.containsKey(issue):
        _issues[issue]!.addAll({'state': 'open', 'how': null});
        _mac.say('issue', {'issue': _issueRow(_issues[issue]!)});
      case '/backlog/:id/promote' when _issues.containsKey(issue):
        final from = _issues[issue]!..addAll({'state': 'task', 'how': 'T3199 does it.'});
        _mac.say('issue_gone', {'ref': issue});
        _task(null, null, from['title']! as String, 'queued', ref: 'T3199', project: from['project']! as String);
        _start('T3199');
        return {'ok': true, 'ref': 'T3199', 'status': 'queued'};
      default:
        return null;
    }
    return {'ok': true, 'limit_hint': null};
  }

  // Words

  static const _steps = [
    'Plan', 'Layout', 'Words', 'Pictures', 'Links', 'Small screens', 'Dark look', 'Checks', 'Speed', //
  ];
  static const _parts = ['the front page', 'the project page', 'the news', 'the contact form', 'search', 'every page'];
  static const _wavesOf = ['map', 'story', 'sheet'];
  static const _long =
      'Every project the studio has built since 2004 has a page with its photos, its place on a map and who worked on '
      'it. The old site’s addresses all lead to the new pages, and each page loads in under a second on a phone.\n\n'
      'The people at the studio can add a project themselves, with no help, in under ten minutes.\n\n'
      'A project prints on one sheet of paper, with its first photo and its facts.';
  /// As agents write it.
  static const _marked =
      '**The check with VoiceOver hasn’t been run yet**, so it isn’t finished.\n'
      '- `flutter test` passes\n'
      '- the dial follows [the slider pattern](https://www.w3.org/WAI/ARIA/apg/patterns/slider/)\n'
      '- the room’s limit came from T2001';
  static const _dial =
      'Draw a **round dial** that sets the volume of one room. It turns with one finger, clicks lightly at every tenth '
      'step, and shows the number in the middle.\n\nVoiceOver reads the room and the number, and a swipe up or down '
      'changes it by five. The dial never goes past the room’s own limit.\n\nWhen the room is muted, the dial is grey '
      'and keeps its place, so turning it on again brings back the volume it had before.';
  static const _found = [
    'A release with no tag shows an empty page',
    'The photo picker forgets the last folder',
    'Say how long a build has been running',
    'Remove the old colour names',
    'The map jumps when you zoom out',
    'Keep the scroll place after a reload',
    'Two buttons share one shortcut',
    'Rename the settings file',
    'A long title pushes the date off the row',
    'Show the size of a file before it opens',
    'The clock is an hour off after a flight',
    'Drop the second logging library',
    'Copying a table loses its lines',
    'Offer the last project first',
    'The menu stays open after a pick',
    'Fold the test helpers into one file',
  ];
}
