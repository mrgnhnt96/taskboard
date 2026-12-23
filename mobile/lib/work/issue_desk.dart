import '../api/act.dart';
import '../compose/drafts.dart' show quoted;
import '../frame/frame.dart';
import '../models/later.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../parts/undo_bar.dart';
import '../store/contents.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'dropped.dart';
import 'work_desk.dart';

extension Dropping on Frame {
  /// It was dropped here: it can be taken back at once, or later from the backlog.
  void dropped(MacStore mac, IssueRow issue) {
    final one = droppedIssues.add(mac, issue);
    offer(
      Undo('${quoted(issue.title)} dropped', act: one == null ? null : () => droppedIssues.reopen(one, mac).ignore()),
    );
  }
}

/// Drops an item from its row in the backlog.
Future<void> dropIssue(Frame frame, MacStore mac, IssueRow issue, Deed deed) =>
    deed.ask(Doing.drop, Act.dropIssue(issue.ref), mac, then: (_) {
      Haptic.sent.play();
      frame.dropped(mac, issue);
    });

/// One item of a backlog: starting it as a task, or dropping it.
class IssueDesk extends WorkDesk<Issue> {
  IssueDesk(MacStore mac, Frame frame, Place place, String ref) : super(mac, frame, place, ref, mac.issue(ref));

  Made? _made;

  Issue? get issue => value;

  /// The task it became.
  Made? get made => _made;
  bool get isOpen => issue?.state == 'open' && _made == null;
  bool get isDropped => issue?.state == 'drop' && _made == null;
  bool get canReopen => isDropped && mac.canReopenIssues;

  @override
  String? get state => issue?.state;

  Future<void> start() => ask(
    Doing.start,
    Act.promote(ref),
    then: (made) {
      _made = made;
      done();
    },
  );

  Future<void> drop() => ask(
    Doing.drop,
    Act.dropIssue(ref),
    then: (_) {
      Haptic.sent.play();
      if (issue case final issue?) frame.dropped(mac, issue);
      frame.close(place);
    },
  );

  Future<void> reopen() => ask(
    Doing.reopen,
    Act.reopenIssue(ref),
    then: (_) {
      frame.droppedIssues.remove(mac.id, ref);
      done();
    },
  );
}
