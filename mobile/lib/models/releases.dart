import 'json.dart';

enum ReleaseState { unreleased, building, out, failed, unknown }

class Release extends Model {
  Release(super.json)
    : ref = json['ref']! as String,
      project = json['project']! as String,
      name = json['name'] as String?,
      notes = json['notes'] as String?,
      tasks = json['tasks']! as int,
      state = wordOf(ReleaseState.values, json['state']! as String, ReleaseState.unknown),
      cutAt = maybeDate(json['cut_at']),
      failedAt = maybeDate(json['failed_at']),
      failedReason = json['failed_reason'] as String?,
      runUrl = json['run_url'] as String?,
      pageUrl = json['page_url'] as String?,
      cut = textsOf(json['cut']);

  final String ref;
  final String project;
  final String? name;
  final String? notes;
  final int tasks;
  final ReleaseState state;
  final DateTime? cutAt;
  final DateTime? failedAt;
  final String? failedReason;
  final String? runUrl;
  final String? pageUrl;
  final List<String> cut;
}

/// A task or pull request that went into a release.
class ReleaseWork extends Row {
  ReleaseWork(super.json)
    : ref = json['ref']! as String,
      title = json['title']! as String,
      goal = json['goal'] as String?,
      pr = json['pr'] as int?;

  final String ref;
  final String title;
  final String? goal;
  final int? pr;

  @override
  String get id => ref;
}

/// A project's releases. With releases off, only `on` is there.
class Releases extends Model {
  Releases(super.json)
    : project = json['project'] as String?,
      on = json['on']! as bool,
      unreleased = json['unreleased'] as int?,
      releases = maybeList(json['releases'], MadeRelease.new),
      total = json['total'] as int?,
      pending = maybe(json['pending'], PendingRelease.new),
      dropped = maybe(json['dropped'], DroppedRelease.new),
      more = json['more'] as bool?;

  final String? project;
  final bool on;
  final int? unreleased;
  final List<MadeRelease>? releases;
  final int? total;
  final PendingRelease? pending;
  final DroppedRelease? dropped;
  final bool? more;
}

class MadeRelease extends Row {
  MadeRelease(super.json)
    : id = json['id']! as int,
      ref = json['ref']! as String,
      project = json['project']! as String,
      name = json['name']! as String,
      notes = json['notes'] as String?,
      cutAt = maybeDate(json['cut_at']),
      failedAt = maybeDate(json['failed_at']),
      failedReason = json['failed_reason'] as String?,
      tasks = json['tasks']! as int,
      shipped = json['shipped'] as bool?,
      runLooking = json['run_looking'] as bool?,
      line = json['line'] as String?,
      channel = json['channel'] as String?,
      version = json['version'] as String?,
      runUrl = json['run_url'] as String?,
      pageUrl = json['page_url'] as String?;

  @override
  final int id;
  final String ref;
  final String project;
  final String name;
  final String? notes;
  final DateTime? cutAt;
  final DateTime? failedAt;
  final String? failedReason;
  final int tasks;

  /// Whether its build came out. Null when the board can't see one.
  final bool? shipped;

  /// The board is still finding its build.
  final bool? runLooking;
  final String? line;
  final String? channel;
  final String? version;
  final String? runUrl;
  final String? pageUrl;
}

/// The release that's being cut, or will be once its work is done.
class PendingRelease extends Model {
  PendingRelease(super.json)
    : project = json['project']! as String,
      name = json['name']! as String,
      notes = json['notes'] as String?,
      after = listOf(json['after'], ReleaseWaitsFor.new),
      now = json['now'] as bool?,
      running = json['running'] as bool?,
      runningAt = maybeDate(json['running_at']),
      log = maybeTexts(json['log']),
      logLines = json['log_lines'] as int?;

  final String project;
  final String name;
  final String? notes;
  final List<ReleaseWaitsFor> after;
  final bool? now;
  final bool? running;
  final DateTime? runningAt;

  /// The last lines its script said, out of `logLines`.
  final List<String>? log;
  final int? logLines;
}

class ReleaseWaitsFor extends Model {
  ReleaseWaitsFor(super.json)
    : ref = json['ref']! as String,
      state = json['state']! as String,
      why = json['why'] as String?,
      title = json['title'] as String?,
      done = json['done'] as int?,
      total = json['total'] as int?;

  final String ref;
  final String state;
  final String? why;
  final String? title;

  /// How far a goal is.
  final int? done;
  final int? total;
}

class DroppedRelease extends Model {
  DroppedRelease(super.json)
    : name = json['name']! as String,
      why = json['why'] as String?,
      at = maybeDate(json['at']),
      next = json['next'] as String?;

  final String name;
  final String? why;
  final DateTime? at;
  final String? next;
}
