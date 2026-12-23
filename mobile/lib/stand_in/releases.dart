import 'dart:async';
import 'dart:math';

import 'package:clock/clock.dart';

import '../api/call.dart';
import '../models/json.dart';
import 'fixtures.dart';
import 'mac.dart';

/// Releases on a stand-in Mac: some that came out, one that failed, one that waits, and cuts that build a moment later.
/// Its work hours and alerts can be changed too.
class StandInReleases {
  StandInReleases(this._mac, {bool isBusy = false, this.pace = const Duration(seconds: 4)}) {
    final tells = _mac.tells, does = _mac.does;
    _mac
      ..tells = ((route, target) => _tell(route, target) ?? tells?.call(route, target))
      ..does = (route, asked) => _do(route, asked) ?? does?.call(route, asked);
    isBusy ? _fillMany() : _fillOne();
  }

  final StandInMac _mac;

  /// How long each step of a cut takes.
  final Duration pace;

  static const _script = ['Reading the changes', 'Writing the notes', 'Checking the version', 'Tagging the release'];

  final _projects = <String, _Shelf>{};
  final _building = <String, Timer>{};
  var _next = 9;

  // What there is

  void _fillOne() {
    final webapp = _projects['webapp'] = _Shelf([
      _work(11, 'Store gift cards', goal: 'G3', pr: 482),
      _work(12, 'Show a gift card’s balance', goal: 'G3', pr: 485),
      _work(18, 'The search field keeps its words', pr: 488),
    ]);
    _made(webapp, 'webapp', 'v2.3.0', days: 12, notes: 'A shorter way to pay.', tasks: 6);
    _made(webapp, 'webapp', 'v2.4.0', notes: 'Gift cards and faster search.', tasks: 11, failed: 'The upload step timed out.');
  }

  void _fillMany() {
    final taskboard = _projects['taskboard'] = _Shelf([
      for (final (n, title) in const [
        'Drag a card to any width', 'Cards keep their place after a restart', 'Charts drop their labels when narrow',
        'Three new cards for goals', 'A card can be put back', //
      ].indexed)
        _work(4201 + n, title, goal: 'G298', pr: 1301 + n),
      for (final (n, title) in const ['Notes open where they were left', 'A quieter bell', 'Dates say the weekday'].indexed)
        _work(4211 + n, title, goal: 'G401', pr: 1311 + n),
      _work(4220, 'The clock is on time after a nap', pr: 1320),
    ]);
    _made(taskboard, 'taskboard', 'v2.3.1', days: 19, tasks: 5, failed: 'The tests failed.');
    _made(taskboard, 'taskboard', 'v2.3.2', days: 19, tasks: 5);
    _made(taskboard, 'taskboard', 'v2.4.0', days: 11, tasks: 31);
    _made(taskboard, 'taskboard', 'v2.4.1', days: 4, tasks: 12,
      notes: '## A quieter start page\n- What needs you comes first\n- **Everything else** is folded away');
    final bridge = _projects['roon-bridge'] = _Shelf([_work(4230, 'Rooms come back after a power cut', pr: 88)]);
    _made(bridge, 'roon-bridge', 'v1.2.4', days: 23, tasks: 4);
    _made(bridge, 'roon-bridge', 'v1.3.0', tasks: 3, notes: 'Rooms can be grouped.', failed: 'The upload step timed out.');
    final site = _projects['studio-site'] = _Shelf([
      _work(4240, 'Bigger photos on the start page', goal: 'G330', pr: 201),
      _work(4241, 'A page for each school', goal: 'G330', pr: 202),
    ]);
    _made(site, 'studio-site', 'v3.1', days: 21, tasks: 9);
    site.pending = _pending('studio-site', 'v3.2', after: ['G330']);
  }

  static Json _work(int number, String title, {String? goal, int? pr}) =>
      {'ref': 'T$number', 'title': title, 'goal': goal, 'pr': pr};

  Json _made(_Shelf shelf, String project, String name, {
    int days = 0,
    int tasks = 0,
    String? notes,
    String? failed,
    bool isOut = true,
  }) {
    final at = clock.now().subtract(Duration(days: days, minutes: isOut ? 34 : 0)).toUtc().toIso8601String();
    // The fixtures' push is about R9.
    final id = failed != null && days == 0 ? 9 : ++_next;
    final made = {
      'id': id,
      'ref': 'R$id',
      'project': project,
      'name': name,
      'notes': notes,
      'cut_at': at,
      'failed_at': failed == null ? null : at,
      'failed_reason': failed,
      'tasks': tasks,
      'shipped': failed == null ? isOut : null,
      'run_looking': false,
      'run_url': 'https://github.com/example/$project/actions/runs/$id',
      'page_url': failed == null && isOut ? 'https://github.com/example/$project/releases/tag/$name' : null,
    };
    shelf.releases.insert(0, made);
    return made;
  }

  Json _pending(String project, String name, {String? notes, List<String> after = const []}) => {
    'project': project,
    'name': name,
    'notes': notes,
    'after': [
      for (final ref in after) {'ref': ref, 'state': 'waiting', 'why': null, ..._about(ref)},
    ],
    'now': after.isEmpty,
    'running': false,
    'running_at': null,
    'log': <String>[],
    'log_lines': 0,
  };

  /// What a goal is called and how far it is, from the same Mac.
  Json _about(String ref) {
    final target = '${Call.base}/phone/goals/${ref.substring(1)}';
    final goal =
        _mac.tells?.call(_mac.fixtures.routes.firstWhere((route) => route.method == 'GET' && route.takes(target)), target) ??
        _mac.fixtures.reads.where((read) => read.path == '/phone/goals/${ref.substring(1)}').firstOrNull?.answer;
    return {'title': goal?['name'], 'done': goal?['done'], 'total': goal?['total']};
  }

  // What it says

  static Json _page(List<Json> all, Map<String, String> query) {
    final from = int.tryParse(query['cursor']?.substring(2) ?? '') ?? 0, limit = int.tryParse(query['limit'] ?? '') ?? 30;
    final end = min(from + limit, all.length);
    return {'items': all.sublist(min(from, end), end), 'total': all.length, 'next': end < all.length ? 'c_$end' : null};
  }

  Json? _tell(Route route, String target) {
    final query = queryOf(target), pieces = pathOf(target).split('/');
    switch (route.path) {
      case '/releases':
        final project = query['project'], shelf = _projects[project];
        if (shelf == null) return null;
        final before = int.tryParse(query['before'] ?? ''), limit = int.tryParse(query['limit'] ?? '') ?? 30;
        final left = [
          for (final one in shelf.releases)
            if (before == null || (one['id']! as int) < before) one,
        ];
        return {
          'project': project,
          'on': true,
          'unreleased': shelf.work.length,
          'releases': left.take(limit).toList(),
          'total': shelf.releases.length,
          'pending': shelf.pending,
          'dropped': null,
          'more': left.length > limit,
        };
      case '/phone/releases/:ref':
        return _release(pieces.last, query['project']);
      case '/phone/releases/:ref/work':
        final ref = pieces[pieces.length - 2];
        final shelf = _projects[query['project']] ?? _shelfOf(ref);
        return shelf == null ? null : _page(ref == 'unreleased' ? shelf.work : shelf.went[ref] ?? _older(ref), query);
    }
    return null;
  }

  _Shelf? _shelfOf(String ref) =>
      _projects.values.where((shelf) => shelf.releases.any((one) => one['ref'] == ref)).firstOrNull;

  /// Work of a release from before the app opened.
  List<Json> _older(String ref) {
    final tasks = _shelfOf(ref)?.releases.firstWhere((one) => one['ref'] == ref)['tasks'] as int? ?? 0;
    const titles = ['A shorter start page', 'Lists open faster', 'Words wrap in narrow windows', 'Fewer steps to begin'];
    return [
      for (var n = 0; n < tasks; n++)
        _work(3900 + n, n < titles.length ? titles[n] : 'Small fixes, part ${n - titles.length + 1}', pr: 1200 + n),
    ];
  }

  Json? _release(String ref, String? project) {
    if (ref == 'unreleased') {
      final shelf = _projects[project];
      if (shelf == null) return null;
      return {'ref': ref, 'project': project, 'name': '', 'tasks': shelf.work.length, 'state': 'unreleased', 'cut': <String>[]};
    }
    final made = _shelfOf(ref)?.releases.firstWhere((one) => one['ref'] == ref);
    if (made == null) return null;
    final state = made['failed_at'] != null
        ? 'failed'
        : made['shipped'] == true
        ? 'out'
        : 'building';
    return {...made, 'state': state, 'cut': <String>[]};
  }

  // What it does

  Json? _do(Route route, Asked asked) {
    final fields = asked.fields, project = fields['project'];
    switch (route.path) {
      case '/releases':
        final shelf = _projects[project];
        if (shelf == null) return null;
        final after = maybeTexts(fields['after']) ?? const [];
        shelf.pending = _pending(project! as String, fields['name']! as String, notes: fields['notes'] as String?, after: after);
        if (after.isEmpty) _then(project as String, () => _run(project, shelf));
        _say(project);
      case '/releases/pending/cancel':
        final shelf = _projects[project];
        if (shelf == null) return null;
        _building.remove(project)?.cancel();
        shelf.pending = null;
        _say(project);
      case '/hours':
        late Json hours;
        _mac.change('/phone/mac', (about) {
          final until = fields['today_until'];
          about['hours'] = hours = {...about['hours']! as Json, 'today_until': until == 'off' ? null : until};
        });
        return {'ok': true, 'hours': hours};
      case '/phone/alerts':
        late Json alerts;
        _mac.change('/phone/me', (me) {
          me['alerts'] = alerts = {
            for (final MapEntry(:key, :value) in (me['alerts']! as Json).entries) key: fields[key] ?? value,
          };
        });
        return {'ok': true, 'alerts': alerts};
      default:
        return null;
    }
    return {'ok': true};
  }

  void _say(Object? project) => _mac.say('releases', {'project': project});

  void _then(String project, void Function() step) => _building[project] = Timer(pace, step);

  /// Its script runs, then its build does, then it's out.
  void _run(String project, _Shelf shelf) {
    final pending = shelf.pending = {
      ...shelf.pending!,
      'running': true,
      'running_at': clock.now().toUtc().toIso8601String(),
      'log': _script,
      'log_lines': _script.length,
    };
    _say(project);
    _then(project, () {
      final made = _made(shelf, project, pending['name']! as String,
        notes: pending['notes'] as String?, tasks: shelf.work.length, isOut: false);
      shelf
        ..went[made['ref']! as String] = [...shelf.work]
        ..work.clear()
        ..pending = null;
      _say(project);
      _then(project, () {
        made.addAll({'shipped': true, 'page_url': 'https://github.com/example/$project/releases/tag/${made['name']}'});
        _building.remove(project);
        _say(project);
      });
    });
  }
}

/// One project's releases, the newest first, and what isn't in one yet.
class _Shelf {
  _Shelf(this.work);

  final List<Json> work;
  final releases = <Json>[];
  final went = <String, List<Json>>{};
  Json? pending;
}
