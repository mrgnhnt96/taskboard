import '../api/act.dart';
import '../frame/frame.dart';
import '../models/needs.dart';
import '../models/shared.dart';
import '../models/work.dart';
import '../needs/doing.dart';
import '../store/contents.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import 'start_time.dart';
import 'task_standing.dart';
import 'work_desk.dart';

/// One task, with what was said on it, and what can be done to it.
class TaskDesk extends WorkDesk<Task> {
  TaskDesk(MacStore mac, Frame frame, Place place, String ref)
    : needs = mac.needs(),
      attachments = mac.attachments(ref),
      history = mac.history(ref),
      super(mac, frame, place, ref, mac.task(ref)) {
    for (final list in <Listing>[needs, attachments, history]) {
      list.addListener(tell);
    }
    page.addListener(_follow);
    _follow();
  }

  final Listing<NeedsItem> needs;
  final Listing<Attachment> attachments;
  final Listing<HistoryEntry> history;

  /// The tasks of its goal, all of them.
  Listing<TaskRow>? _beside;
  String? _goal;

  Task? get task => value;

  void _follow() {
    final goal = task?.goal?.ref;
    if (goal == null || goal == _goal) return;
    _goal = goal;
    _beside?.dispose();
    _beside = mac.tasks(goal: goal)..addListener(_readOn);
    _readOn();
  }

  /// Which of them come before this one can only be told from the whole list.
  void _readOn() {
    final list = _beside;
    if (list != null && list.hasMore && !list.isLoadingMore && list.trouble == null && !isOver) list.more().ignore();
    tell();
  }

  List<TaskRow> get beside => _beside?.rows ?? const [];

  /// What has to be done before it starts: the unfinished tasks of earlier waves.
  List<TaskRow> get before {
    final wave = task?.wave;
    if (wave == null) return const [];
    return [
      for (final other in beside)
        if ((other.wave ?? wave) < wave && other.status != TaskStatus.done) other,
    ];
  }

  TaskStage? get stage => switch (task) {
    final task? => TaskStage.of(task, isAfter: before.isNotEmpty),
    null => null,
  };

  @override
  String? get state => switch ((task, stage)) {
    (final task?, final stage?) => stage.look(task, mac).words,
    _ => null,
  };

  @override
  Future<void> refresh() => Future.wait([
    super.refresh(),
    needs.refresh(),
    attachments.refresh(),
    history.refresh(),
    ?_beside?.refresh(),
  ]);

  bool can(Can one) => task?.can.contains(one) ?? false;

  /// What waits on the owner because of it, to open.
  String? get needsKey => task?.needsKey ?? needs.rows.where((item) => item.ref == ref).firstOrNull?.key;

  Future<void> start({bool isEarly = false}) => isEarly
      ? ask(Doing.anyway, Act.start(ref, pastLimit: true))
      : ask(Doing.start, Act.start(ref));

  Future<void> setTime(DateTime at) => ask(Doing.setTime, Act.start(ref, at: minuteText(at)));
  Future<void> dropTime() => ask(Doing.dropTime, Act.unscheduleTask(ref));
  Future<void> resume() => ask(Doing.resume, Act.resume(ref, Resume.reopen));
  Future<void> restart() => ask(Doing.restart, Act.resume(ref, Resume.reopen));
  Future<void> startAgain() => ask(Doing.tryAgain, Act.start(ref));
  Future<void> tryAgain() => ask(Doing.tryAgain, Act.tryAgain(ref));
  Future<void> stop() => ask(Doing.stop, Act.stop([ref]));

  /// The goal stopped at this task's wave, and can go on without it.
  NeedsItem? get skippable {
    final task = this.task;
    if (task == null || task.goal == null) return null;
    return needs.rows
        .where(
          (item) =>
              item.kind == NeedsKind.stage &&
              (item.goal?.ref ?? item.ref) == task.goal!.ref &&
              item.wave == task.wave &&
              item.can.contains(Can.continue_),
        )
        .firstOrNull;
  }

  Future<void> skip() async {
    final item = skippable;
    if (item == null) return;
    final face = item.faceId.contains(Can.continue_);
    await ask(Doing.carryOn, Act.continueWave(task!.goal!.ref, item.wave!, item.key, face: face));
  }

  @override
  void dispose() {
    needs.dispose();
    attachments.dispose();
    history.dispose();
    _beside?.dispose();
    super.dispose();
  }
}
