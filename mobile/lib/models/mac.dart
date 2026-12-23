import 'json.dart';

class Mac extends Model {
  Mac(super.json)
    : id = json['id']! as String,
      name = json['name']! as String,
      version = json['version']! as String,
      localUrl = json['local_url'] as String?,
      awayUrl = json['away_url'] as String?,
      api = json['api']! as int,
      minApi = json['min_api']! as int,
      features = textsOf(json['features']),
      tz = json['tz']! as String,
      running = Running(json['running']! as Json),
      needs = json['needs']! as int,
      hours = Hours(json['hours']! as Json),
      usage = listOf(json['usage'], Usage.new);

  final String id;
  final String name;
  final String version;
  final String? localUrl;
  final String? awayUrl;
  final int api;
  final int minApi;
  final List<String> features;
  final String tz;
  final Running running;
  final int needs;
  final Hours hours;
  final List<Usage> usage;
}

class Running extends Model {
  Running(super.json) : goals = json['goals']! as int, tasks = json['tasks']! as int;

  final int goals;
  final int tasks;
}

class Hours extends Model {
  Hours(super.json)
    : on = json['on']! as bool,
      open = json['open']! as bool,
      span = json['span'] as String?,
      todayUntil = json['today_until'] as String?,
      nextOpen = json['next_open'] as String?;

  final bool on;
  final bool open;
  final String? span;

  /// `HH:MM` on the Mac's clock.
  final String? todayUntil;
  final String? nextOpen;
}

class Usage extends Model {
  Usage(super.json)
    : key = json['key']! as String,
      label = json['label']! as String,
      pct = (json['pct']! as num).toDouble(),
      resetsAt = maybeDate(json['resets_at']);

  final String key;
  final String label;
  final double pct;
  final DateTime? resetsAt;
}

class Alerts extends Model {
  Alerts(super.json)
    : question = json['question']! as bool,
      approve = json['approve']! as bool,
      broken = json['broken']! as bool,
      idle = json['idle']! as bool,
      finished = json['finished']! as bool;

  final bool question;
  final bool approve;
  final bool broken;
  final bool idle;
  final bool finished;
}

enum PushState {
  on,
  noToken,
  refused,

  /// The Mac has no push key set up.
  off,
  unknown,
}

class Push extends Model {
  Push(super.json)
    : state = wordOf(PushState.values, json['state']! as String, PushState.unknown),
      why = json['why'] as String?;

  final PushState state;
  final String? why;
}

/// What the Mac knows about this phone.
class Me extends Model {
  Me(super.json)
    : phone = PairedPhone(json['phone']! as Json),
      alerts = Alerts(json['alerts']! as Json),
      push = Push(json['push']! as Json);

  final PairedPhone phone;
  final Alerts alerts;
  final Push push;
}

class PairedPhone extends Model {
  PairedPhone(super.json)
    : id = json['id']! as String,
      name = json['name']! as String,
      keyType = json['key_type']! as String,
      pairedAt = dateOf(json['paired_at']);

  final String id;
  final String name;
  final String keyType;
  final DateTime pairedAt;
}

class Project extends Row {
  Project(super.json)
    : name = json['name']! as String,
      canRun = json['can_run']! as bool,
      releases = json['releases']! as bool;

  final String name;
  final bool canRun;
  final bool releases;

  @override
  String get id => name;
}
