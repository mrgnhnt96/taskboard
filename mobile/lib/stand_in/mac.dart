import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:clock/clock.dart';

import '../api/call.dart';
import '../compose/listener.dart';
import '../compose/picker.dart';
import '../connect/addresses.dart';
import '../connect/pace.dart';
import '../connect/turn.dart';
import '../connect/wire.dart';
import '../models/json.dart';
import '../needs/back.dart';
import '../sign/coding.dart';
import '../sign/keys.dart';
import '../sign/signer.dart';
import '../store/files.dart';
import '../store/saved_mac.dart';
import '../store/world.dart';
import 'busy.dart';
import 'fixtures.dart';
import 'keys.dart';
import 'listener.dart';
import 'p256.dart';
import 'picker.dart';
import 'surroundings.dart';

/// What a stand-in Mac got asked.
class Asked {
  const Asked(this.method, this.target, this.address, this.headers, this.body);

  final String method;
  final String target;
  final Uri address;
  final Map<String, String> headers;
  final Uint8List? body;

  String get path => pathOf(target);
  bool get face => headers.containsKey('X-Phone-Face-Signature');
  /// A file is nothing but its bytes.
  bool get isFile => path == '${Call.base}/phone/files';
  Json get fields => body == null || isFile ? const {} : jsonDecode(utf8.decode(body!)) as Json;

  Stamp? get _stamp {
    final (time, nonce) = (int.tryParse(headers['X-Phone-Time'] ?? ''), headers['X-Phone-Nonce']);
    return time == null || nonce == null || fromBase64url(nonce)?.length != 16 ? null : Stamp(time, nonce);
  }
}

/// A Mac made of the contract's fixtures, for tests and to look at a screen without a real one. It checks requests the
/// way the daemon does, answers them from the fixtures, and has an event stream to say things on.
class StandInMac implements Wire {
  StandInMac(this.fixtures, {this.id = first, this.name = 'Studio', KeyPair? keys})
    : _keys = keys ?? StandInKeys(fixtures).pair;

  /// The Mac the fixtures are about, and this phone's id there.
  static const first = 'mac_5dQ0hZ7rTqWc';
  static const second = 'mac_Jt4kVb2NxE8s';
  static const phone = 'ph_9sKd2LmXa0Qe';

  static final local = Uri.parse('https://192.168.1.20:8443');
  static final away = Uri.parse('https://studio.tail1234.ts.net:8443');

  final Fixtures fixtures;
  final String id;
  final String name;
  final KeyPair _keys;

  /// The addresses it answers at.
  Set<Uri> answersAt = {local, away};

  /// Those that take a request and never say anything.
  Set<Uri> silentAt = {};

  /// How far its clock is ahead, in milliseconds.
  int ahead = 0;

  /// The clock itself, for fixtures signed at a set time.
  int? now;
  bool takesSoftwareKeys = true;

  /// The oldest and newest API it speaks.
  ({int oldest, int newest}) speaks = (oldest: Signer.api, newest: Signer.api);
  bool isPaired = true;

  /// Answers these paths, whatever their query, with an error of this code.
  final refuses = <String, String>{};

  /// Says this for reads of these targets, in place of the fixtures. Those with a query first.
  final answers = <String, Json>{};

  /// The time where it is, wherever the machine that runs it is.
  DateTime get itsNow => onClockOf(_answer('/phone/mac')['tz'] as String?, clock.now());

  /// Its board, when it's a busy one.
  Busy? busy;

  /// Answers reads before anything else does. Null leaves one to the rest.
  Json? Function(Route route, String target)? tells;

  /// Does what was asked for. What it returns is the answer, in place of the fixtures'.
  Json? Function(Route route, Asked asked)? does;

  /// What it has at `/tasks/files`, by path.
  final files = <String, Answer>{};

  /// Until when it holds an answer that may wait for work hours, in place of the fixtures' time.
  String? heldUntil;

  /// Does what's asked and then drops the connection.
  bool losesAnswers = false;

  /// The text a new stream starts with. Null: `hello`, then what was missed.
  String? opening;

  /// The code its pairing screen shows.
  String? code;

  /// The six digits it shows while pairing, when they aren't the right ones.
  String? check;
  Duration codeLasts = const Duration(minutes: 2);

  /// Its owner says yes to any phone, a second later.
  bool saysYes = false;

  /// Files take until this is done to get there. Null: no time.
  Completer<void>? holdsFiles;
  var _files = 0;

  /// The pictures and files that got to it, by the number it gave them.
  final received = <int, ({String name, Answer answer})>{};

  /// Every request that got to it.
  final asked = <Asked>[];

  /// Those it took before.
  final nonces = <String>{};
  final _said = <({String id, String text})>[];
  var _count = 0;
  StreamController<List<int>>? _stream;
  StreamController<List<int>>? _pairing;

  Iterable<Asked> askedFor(String method, String path) =>
      asked.where((one) => one.method == method && one.path == '${Call.base}$path');
  List<Asked> get streams => [...askedFor('GET', '/phone/events')];

  // The stream

  /// Says something on the stream, and keeps it for a phone that isn't listening now.
  void say(String event, Json data) {
    final id = 'stand-in-${++_count}';
    final text = 'id: $id\nevent: $event\ndata: ${_mine(jsonEncode(data))}\n\n';
    _said.add((id: id, text: text));
    _stream?.add(utf8.encode(text));
  }

  /// Drops the stream, as a lost connection does.
  void drop() {
    _stream
      ?..addError(WireError.lost)
      ..close().ignore();
    _stream = null;
  }

  /// Restarts it: the ids it gave out mean nothing any more.
  void restart() {
    drop();
    _said.clear();
  }

  String _greeting(String? last) {
    if (opening case final opening?) return _mine(opening);
    final mac = answers['${Call.base}/phone/mac'] ?? _answer('/phone/mac');
    final hello = 'event: hello\ndata: ${_mine(jsonEncode({'mac': mac}))}\n\n';
    if (last == null) return hello;
    final place = _said.indexWhere((one) => one.id == last);
    if (place < 0) return '${hello}event: reset\ndata: {}\n\n';
    return hello + _said.skip(place + 1).map((one) => one.text).join();
  }

  // Pairing

  /// What its owner presses while a phone waits to be paired. `no` turns the phone down.
  void decide([({String code, String text})? no]) {
    final (event, data) = no == null
        ? ('paired', {
            'phone': {'id': phone, 'name': "Alex's iPhone"},
            'mac': _answer('/phone/mac'),
          })
        : ('refused', {'code': no.code, 'error': no.text});
    _pairing
      ?..add(utf8.encode('event: $event\ndata: ${_mine(jsonEncode(data))}\n\n'))
      ..close().ignore();
    _pairing = null;
  }

  /// Drops the connection of the phone that waits.
  void dropPairing() {
    _pairing
      ?..addError(WireError.lost)
      ..close().ignore();
    _pairing = null;
  }

  bool get isAskedToPair => _pairing != null;

  Answer _pair(Asked asked) {
    final (code, request, face) = switch (asked.fields) {
      {'code': final String code, 'request_key': {'public': final String request}, 'face_key': {'public': final String face}} =>
        (code, request, face),
      _ => (null, '', ''),
    };
    if (code == null) return _refusal('bad_request');
    if (!_holds(asked, request) || !_holds(asked, face, face: true)) return _refusal('bad_signature');
    if (code != this.code) return _refusal('bad_code');
    final waiting = {
      'pairing': 'p_1',
      'check': check ?? checkNumber(code: code, request: request, face: face),
      'expires_at': DateTime.now().toUtc().add(codeLasts).toIso8601String(),
    };
    return Answer(200, _stream200, utf8.encode('event: waiting\ndata: ${jsonEncode(waiting)}\n\n'));
  }

  // Wire

  static const _stream200 = {'Content-Type': 'text/event-stream'};

  @override
  void refresh() {}
  @override
  void close() {}

  @override
  Future<OpenAnswer> open(WireRequest request) async {
    final head = await send(request);
    if (head.status != 200) return OpenAnswer(head, const Stream.empty());
    final more = StreamController<List<int>>();
    if (head.body.isNotEmpty) {
      more.add(head.body);
      _pairing = more;
      if (saysYes) Timer(const Duration(seconds: 1), decide);
      return OpenAnswer(Answer(200, head.headers), more.stream);
    }
    final old = _stream;
    _stream = more;
    // In the same go, so nothing said meanwhile is lost or comes twice.
    more.add(utf8.encode(_greeting(request.headers['Last-Event-ID'])));
    if (old != null) {
      // The old stream closes before the new one answers, as it can on a network.
      old.close().ignore();
      await Future<void>.delayed(const Duration(milliseconds: 5));
    }
    return OpenAnswer(head, more.stream);
  }

  @override
  Future<Answer> send(WireRequest request) async {
    if (silentAt.contains(request.address)) {
      await Future<void>.delayed(request.timeout);
      throw WireError.notSent;
    }
    await Future<void>.value();
    if (!answersAt.contains(request.address) || (request.until?.isOver ?? false)) throw WireError.notSent;
    final asked = Asked(request.method, request.target, request.address, request.headers, request.body);
    this.asked.add(asked);
    final answer = _handle(asked);
    if (asked.isFile && answer.status == 200) await _arrive(request.until);
    if (losesAnswers) throw WireError.lost;
    return Answer(answer.status, {
      'X-Taskboard-Mac': id,
      ...answer.headers,
    }, files.containsKey(asked.path) ? answer.body : utf8.encode(_mine(utf8.decode(answer.body))));
  }

  Future<void> _arrive(Turn? until) async {
    if (holdsFiles case final held?) {
      final stopped = Completer<void>();
      until?.onEnd(stopped.complete);
      await Future.any([held.future, stopped.future]);
    }
    if (until?.isOver ?? false) throw WireError.lost;
  }

  /// Says yes or no in the order docs/PHONE-API.md's "How the daemon checks a request" has.
  Answer _handle(Asked asked) {
    final path = asked.path;
    if (path == '${Call.base}/phone/pair') return _pair(asked);
    final listed = [
      for (final route in fixtures.routes)
        if (route.takes(path)) route,
    ];
    if (listed.isEmpty) return _refusal('not_listed');
    final route = listed.where((route) => route.method == asked.method).firstOrNull;
    if (route == null) return _refusal('wrong_method');
    final api = int.tryParse(asked.headers['X-Phone-Api'] ?? '');
    if (api == null) return _refusal('unsigned');
    if (api < speaks.oldest) return _refusal('old_app');
    if (api > speaks.newest) return _refusal('old_mac');

    final (phone, stamp) = (asked.headers['X-Phone-Id'], asked._stamp);
    if (phone == null || stamp == null || !asked.headers.containsKey('X-Phone-Signature')) return _refusal('unsigned');
    if (!isPaired || phone != StandInMac.phone) return _refusal('unpaired');
    if (!takesSoftwareKeys && _keys.request.type == 'software') return _refusal('software_key');
    if (!_holds(asked, _keys.request.point)) return _refusal('bad_signature');
    final now = this.now ?? DateTime.now().millisecondsSinceEpoch + ahead;
    if ((now - stamp.time).abs() > 60000) {
      return _json(401, {'error': 'The clocks are more than a minute apart.', 'code': 'clock', 'now': now});
    }
    if (!nonces.add(stamp.nonce)) return _refusal('replayed');

    final given = {...queryOf(asked.target).keys, ...asked.fields.keys};
    if (!{...route.query, ...route.body}.containsAll(given) || !given.containsAll(route.required)) {
      return _refusal('bad_request');
    }
    final exchange = route.method == 'GET' ? _told(route, asked.target) ?? _read(route, asked.target) : _act(route, asked);
    final needsFace = route.face == 'yes' || route.face == 'depends' && (exchange?.face ?? true);
    if (asked.face ? !_holds(asked, _keys.face.point, face: true) : needsFace) return _refusal('needs_face_id');
    if (refuses[path] case final code?) return _refusal(code);
    if (route.path == '/phone/events') return Answer(200, _stream200);
    if (files[path] case final file?) return file;
    if (asked.isFile) {
      final name = queryOf(asked.target)['name']!, bytes = asked.body!;
      final file = {'id': ++_files, 'name': name, 'bytes': bytes.length};
      received[_files] = (name: name, answer: Answer(200, {'Content-Type': 'application/octet-stream'}, bytes));
      return _json(200, {'ok': true, 'file': file});
    }
    if (route.method != 'GET') {
      if (does?.call(route, asked) case final answer?) return _json(200, answer);
    }
    return exchange?.answer == null ? _refusal('not_found') : _json(exchange!.status, exchange.answer!);
  }

  bool _holds(Asked asked, String key, {bool face = false}) {
    final stamp = asked._stamp;
    final signature = fromBase64url(asked.headers[face ? 'X-Phone-Face-Signature' : 'X-Phone-Signature'] ?? '');
    final point = fromBase64url(key);
    if (stamp == null || signature == null || point == null) return false;
    final lines = Signer(mac: id, phone: asked.headers['X-Phone-Id'] ?? '', keys: _keys).lines(
      method: asked.method,
      target: asked.target,
      body: asked.body,
      stamp: stamp,
      face: face,
    );
    return P256.holds(point, utf8.encode(lines), signature);
  }

  // Answers

  /// Changes fields of what a read says.
  void change(String path, void Function(Json fields) change) {
    final target = '${Call.base}$path';
    final fields = {...answers[target] ?? fixtures.reads.firstWhere((read) => read.path == target).answer!};
    change(fields);
    answers[target] = fields;
  }

  Exchange? _told(Route route, String target) {
    if (tells?.call(route, target) case final answer?) return Exchange(route: route.path, target: target, answer: answer);
    final (path, query) = (pathOf(target), queryOf(target));
    final closer = answers.entries
        .where(
          (one) =>
              one.key != path &&
              pathOf(one.key) == path &&
              queryOf(one.key).entries.every((item) => query[item.key] == item.value),
        )
        .firstOrNull;
    final answer = closer?.value ?? answers[path];
    return answer == null ? null : Exchange(route: route.path, target: target, answer: _only(query['state'], answer));
  }

  /// The fixture asked for the same way, or as near as they have. A list they don't have is empty.
  Exchange? _read(Route route, String target) {
    final all = [
      for (final read in fixtures.reads)
        if (read.path == pathOf(target)) read,
    ];
    Json without(String target, Set<String> names) => {...queryOf(target)}..removeWhere((name, _) => names.contains(name));
    for (final names in [
      {'limit'},
      {'limit', 'project'},
    ]) {
      for (final read in all) {
        if (sameJson(without(read.target, names), without(target, names))) return read;
      }
    }
    Exchange says(Json answer) => Exchange(route: route.path, target: target, answer: answer);
    if (route.path == '/search') return says({'project': null, 'hits': <Object?>[]});
    if (!route.query.contains('cursor')) return all.firstOrNull;
    if (route.path == '/phone/ideas' && all.isNotEmpty) {
      return says(_only(queryOf(target)['state'], all.first.answer!));
    }
    return says({'items': <Object?>[], 'total': 0, 'next': null});
  }

  /// A list with only what's in a state.
  static Json _only(String? state, Json list) {
    if (state == null || list['items'] is! List) return list;
    final some = [
      for (final item in listOf(list['items'], (item) => item))
        if (item['state'] == state) item,
    ];
    return {...list, 'items': some, 'total': some.length};
  }

  Exchange? _act(Route route, Asked asked) {
    final all = fixtures.actions.where((action) => action.route == route.path);
    final body = _withoutId(asked.fields);
    if (heldUntil case final until? when body['when'] == 'morning') {
      return Exchange(route: route.path, target: asked.target, answer: {'ok': true, 'held_until': until, 'files': _kept(body)});
    }
    return all.where((one) => one.target == asked.target && one.body != null && sameJson(_withoutId(one.body!), body)).firstOrNull ??
        all.where((one) => one.status == 200 && one.face == asked.face).firstOrNull;
  }

  /// What an answer goes with: the files it keeps, then the ones that were sent.
  List<Json> _kept(Json body) => [
    for (final id in body['keep'] as List<Object?>? ?? const []) {'id': id, 'name': _names[id] ?? 'Shop front.jpg'},
    for (final file in body['files'] as List<Object?>? ?? const [])
      if (received[file] case final sent?) _named(++_attachments, sent.name),
  ];

  /// An attachment's own number, which isn't the one its file was sent under.
  var _attachments = 60;
  final _names = <int, String>{};
  Json _named(int id, String name) => {'id': id, 'name': _names[id] = name};

  static Json _withoutId(Json body) => {...body}..remove('request_id');

  Json _answer(String route) => fixtures.reads.firstWhere((read) => read.route == route).answer!;
  Answer _refusal(String code) => fixtures.errors[code]!;
  static Answer _json(int status, Json answer) =>
      Answer(status, const {'Content-Type': 'application/json'}, utf8.encode(jsonEncode(answer)));

  /// The fixtures are all about one Mac. Another stand-in says the same under its own id and name.
  String _mine(String text) =>
      id == first ? text : text.replaceAll(first, id).replaceAll('"name":"Studio"', '"name":"$name"');

  // In the app

  /// Tells its wire apart from another stand-in's.
  String get cert => fingerprint(utf8.encode(id));

  SavedMac get record => SavedMac(
    id: id,
    name: name,
    phone: const SavedPhone(id: phone, name: "Alex's iPhone"),
    cert: cert,
    addresses: Addresses(local: local, away: away),
  );
}

/// Stand-in Macs on a stand-in network. Nothing is written outside `folder`.
World standInWorld(
  List<StandInMac> macs, {
  required Directory folder,
  StandInSurroundings? surroundings,
  KeyStore? keys,
  Listener? listener,
  Picker? picker,
  Directory? drafts,
  Pace pace = const Pace(),
}) {
  final kept = Files(drafts ?? Directory('${folder.path}/drafts')), picks = picker ?? StandInPicker();
  if (picks is StandInPicker) picks.folder = kept;
  return World(
    keys: keys ?? StandInKeys(macs.first.fixtures),
    surroundings: surroundings ?? StandInSurroundings(),
    wire: (cert) => macs.firstWhere((mac) => mac.cert == cert, orElse: () => macs.first),
    records: Files(Directory('${folder.path}/records')),
    drafts: kept,
    copies: Files(Directory('${folder.path}/copies')),
    opened: Files(Directory('${folder.path}/opened')),
    shared: Files(Directory('${folder.path}/shared')),
    listener: listener ?? StandInListener(),
    picker: picks,
    pace: pace,
  );
}
