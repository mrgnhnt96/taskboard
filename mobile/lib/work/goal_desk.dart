import '../api/act.dart';
import '../frame/frame.dart';
import '../models/needs.dart';
import '../models/shared.dart';
import '../models/work.dart';
import '../needs/doing.dart';
import '../store/contents.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import 'goal_standing.dart';
import 'goal_tasks.dart';
import 'start_time.dart';
import 'work_desk.dart';

/// One goal, with its tasks, and what can be done to it.
class GoalDesk extends WorkDesk<Goal> {
  GoalDesk(MacStore mac, Frame frame, Place place, String ref)
    : needs = mac.needs(),
      attachments = mac.attachments(ref),
      tasks = GoalTasks(mac, ref),
      super(mac, frame, place, ref, mac.goal(ref)) {
    needs.addListener(tell);
    attachments.addListener(tell);
    page.addListener(_hand);
    _hand();
  }

  final Listing<NeedsItem> needs;
  final Listing<Attachment> attachments;
  final GoalTasks tasks;

  void _hand() {
    if (value case final goal?) tasks.take(goal);
  }

  Goal? get goal => value;

  GoalStanding? get standing => switch (goal) {
    final goal? => GoalStanding(goal, needs: needs.isLoaded && !needs.hasMore ? needs.rows : null),
    null => null,
  };

  @override
  String? get state => standing?.look(mac).words;

  @override
  Future<void> refresh() => Future.wait([super.refresh(), tasks.refresh(), needs.refresh(), attachments.refresh()]);

  bool can(Can one) => goal?.can.contains(one) ?? false;

  /// What waits on the owner because of it, to open.
  String? get needsKey => standing?.item?.key ?? goal?.needsKey;

  /// The task that failed. It may be on a page that isn't read yet.
  String? get failedTask => switch (standing?.item) {
    NeedsItem(kind: NeedsKind.failed, :final ref?) => ref,
    _ => tasks.failed,
  };

  Future<void> run({bool isEarly = false}) => isEarly
      ? ask(Doing.anyway, Act.run(ref, pastLimit: true))
      : ask(Doing.runGoal, Act.run(ref));

  Future<void> setTime(DateTime at) => ask(Doing.setTime, Act.run(ref, at: minuteText(at)));
  Future<void> dropTime() => ask(Doing.dropTime, Act.unscheduleGoal(ref));
  Future<void> pause() => ask(Doing.pause, Act.pause(ref));
  Future<void> resume() => ask(Doing.resume, Act.unpause(ref));
  Future<void> restart() => ask(Doing.restart, Act.restart(ref));
  Future<void> stop() => ask(Doing.stopAll, Act.stop([ref]));

  /// The review stop that can end from here.
  NeedsItem? get review => switch (standing) {
    GoalStanding(stage: GoalStage.review, :final item?) when item.wave != null && item.can.contains(Can.continue_) =>
      item,
    _ => null,
  };

  Future<void> carryOn() async {
    final item = review;
    if (item == null) return;
    final face = item.faceId.contains(Can.continue_);
    await ask(Doing.carryOn, Act.continueWave(ref, item.wave!, item.key, face: face));
  }

  @override
  void dispose() {
    needs.dispose();
    attachments.dispose();
    tasks.dispose();
    super.dispose();
  }
}
