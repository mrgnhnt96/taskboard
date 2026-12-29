import 'package:clock/clock.dart';

import '../models/json.dart';
import '../models/needs.dart';
import '../store/mac_store.dart';
import 'back.dart';

/// An answer that waits for work hours to start.
class HeldAnswer {
  const HeldAnswer({
    required this.mac,
    required this.item,
    required this.said,
    required this.time,
    required this.ends,
    this.files = const [],
  });

  /// `until` is a minute on the Mac's clock. Null when it can't be read.
  static HeldAnswer? make(
    MacStore mac,
    NeedsItem item,
    String said,
    String until, {
    List<ReplyFile> files = const [],
  }) {
    final minute = minuteOf(until);
    if (minute == null) return null;
    return HeldAnswer(
      mac: mac.id,
      item: item,
      said: said,
      time: nextWords(minute, now: mac.onItsClock(clock.now())),
      ends: mac.momentOf(minute),
      files: files,
    );
  }

  /// As the Mac lists it.
  static HeldAnswer? listed(MacStore mac, NeedsItem item) => switch (item.held) {
    final held? => make(mac, item, held.said, held.until, files: held.files),
    null => null,
  };

  static HeldAnswer from(Json json) => HeldAnswer(
    mac: json['mac']! as String,
    item: NeedsItem(json['item']! as Json),
    said: json['said']! as String,
    time: json['time']! as String,
    ends: dateOf(json['ends']),
    // An older version of the app saved none.
    files: maybeList(json['files'], ReplyFile.new) ?? const [],
  );

  final String mac;
  final NeedsItem item;
  final String said;

  /// `at 8:00 AM`.
  final String time;
  final DateTime ends;

  /// The pictures and files that its Mac has for it.
  final List<ReplyFile> files;

  String get id => '$mac ${item.id}';

  Json get json => {
    'mac': mac,
    'item': item.json,
    'said': said,
    'time': time,
    'ends': ends.toUtc().toIso8601String(),
    'files': [for (final one in files) one.json],
  };
}

extension Features on MacStore {
  /// It lists the answers it holds, and gives one back to change it.
  bool get listsHeld => mac?.features.contains('held') ?? false;

  /// It takes pictures and files with a reply.
  bool get takesReplyFiles => mac?.features.contains('reply_files') ?? false;

  /// It lists what was closed today, and opens it again.
  bool get canReopen => mac?.features.contains('closed') ?? false;

  /// It has Claude plan a prompt into one task as well as into a goal, and changes a planned task.
  bool get plansTasks => mac?.features.contains('task_plans') ?? false;
}
