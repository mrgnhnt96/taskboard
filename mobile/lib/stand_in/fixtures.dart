import 'dart:convert';
import 'dart:io';

import '../api/call.dart';
import '../connect/wire.dart';
import '../models/json.dart';

/// The contract's fixtures, from docs/phone-api. Only debug builds for a simulator carry them.
class Fixtures {
  Fixtures(this._folder);

  final Directory _folder;

  late final List<Route> routes = listOf(object('routes')['routes'], Route.from);
  late final List<Exchange> reads = [for (final read in objects('reads')) Exchange.from(read)];
  late final List<Exchange> actions = [for (final action in objects('actions')) Exchange.from(action)];

  /// The first answer with each code.
  late final Map<String, Answer> errors = {
    for (final error in objects('errors').reversed)
      (error['answer']! as Json)['code']! as String: Answer(
        error['status']! as int,
        {...?(error['headers'] as Json?)?.cast<String, String>()},
        utf8.encode(jsonEncode(error['answer'])),
      ),
  };

  List<Json> objects(String name) => (_read(name) as List<Object?>).cast<Json>();
  Json object(String name) => _read(name) as Json;

  Object? _read(String name) => jsonDecode(File('${_folder.path}/$name.json').readAsStringSync());
}

/// One line of what a phone may ask.
class Route {
  Route.from(Json json)
    : method = json['method']! as String,
      path = json['path']! as String,
      face = json['face']! as String,
      query = maybeTexts(json['query']) ?? const [],
      body = maybeTexts(json['body']) ?? const [],
      required = textsOf(json['required']);

  final String method;
  final String path;

  /// `yes`, `no` or `depends`.
  final String face;
  final List<String> query;
  final List<String> body;
  final List<String> required;

  /// Whether a path is this route's. A piece that starts with a colon stands for anything.
  bool takes(String asked) {
    final mine = (path.startsWith('/tasks/files') ? path : '${Call.base}$path').split('/');
    final theirs = asked.split('/');
    return mine.length == theirs.length &&
        mine.indexed.every((piece) => piece.$2.startsWith(':') || piece.$2 == theirs[piece.$1]);
  }
}

/// Something asked, and its answer.
class Exchange {
  const Exchange({required this.route, required this.target, this.status = 200, this.body, this.face = false, this.answer});

  Exchange.from(Json json)
    : route = json['route']! as String,
      target = json['target']! as String,
      status = json['status']! as int,
      body = json['body'] as Json?,
      face = json['face'] as bool? ?? false,
      answer = switch (json['answer']) {
        final Json answer => answer,
        _ => null,
      };

  final String route;
  final String target;
  final int status;
  final Json? body;
  final bool face;

  /// Null for the event stream, whose answer isn't JSON.
  final Json? answer;

  String get path => pathOf(target);
}

String pathOf(String target) => target.split('?').first;
Map<String, String> queryOf(String target) => Uri.parse(target).queryParameters;
