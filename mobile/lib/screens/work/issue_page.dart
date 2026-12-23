import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/later.dart';
import '../../parts/buttons.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/type_style.dart';
import '../../work/issue_desk.dart';
import '../../work/issue_look.dart';
import 'desked.dart';
import 'folded_text.dart';
import 'goal_page.dart';
import 'task_page.dart';
import 'two_columns.dart';
import 'work_rows.dart';

/// One item of a Mac's backlog.
class IssuePlace extends Place {
  IssuePlace(this.mac, this.ref);

  @override
  final String mac;
  @override
  final String ref;

  @override
  FrameTab get tab => FrameTab.ideas;

  @override
  Widget page(BuildContext context) => _IssuePage(this, key: ValueKey('$mac $ref'));
}

class _IssuePage extends StatefulWidget {
  const _IssuePage(this.place, {super.key});

  final IssuePlace place;

  @override
  State<_IssuePage> createState() => _IssuePageState();
}

class _IssuePageState extends DeskedState<_IssuePage, IssueDesk> {
  @override
  String get mac => widget.place.mac;
  @override
  String get id => 'issue';
  @override
  String get title => 'Backlog item';

  @override
  IssueDesk make(MacStore mac) => IssueDesk(mac, frame, widget.place, widget.place.ref);

  @override
  Widget page(BuildContext context, IssueDesk desk) {
    final issue = desk.issue, actions = issue == null || desk.isGone ? const <Pill>[] : _actions(desk);
    return PageFrame(
      id: id,
      title: issue?.title ?? title,
      leave: Leave.back,
      macs: [desk.mac],
      head: desk.isGone
          ? PageHead(
              title: 'This item is gone',
              type: TypeStyle.title,
              state: 'No longer there',
              glyph: Glyph.no,
              about: desk.mac.name,
            )
          : issue == null
          ? null
          : _head(desk, issue),
      refresh: desk.refresh,
      notice: noticeOf(desk, canAct: desk.made == null && actions.isNotEmpty),
      actions: actions,
      slivers: [
        if (issue != null && !desk.isGone)
          SliverToBoxAdapter(child: _Body(issue, desk))
        else if (!desk.isGone)
          waitingFor(desk, unreadable: 'This item can’t be read.'),
      ],
    );
  }

  PageHead _head(IssueDesk desk, Issue issue) {
    final (state, glyph) = switch (desk.made) {
      _? => ('Started', Glyph.tick),
      null when desk.isOpen => ('${issue.kind.title} · ${agoOf(issue.createdAt)}', issue.kind.glyph),
      null when desk.isDropped => ('Dropped', Glyph.no),
      null => ('Started', Glyph.tick),
    };
    return PageHead(
      title: issue.title,
      type: TypeStyle.title,
      state: state,
      glyph: glyph,
      isLive: desk.made != null || desk.isDropped,
      prose: switch (desk.made) {
        final made? => 'Now task ${made.ref}.',
        null => null,
      },
      about: [issue.ref, issue.project, ?frame.nameOf(desk.mac)].join(' · '),
      link: switch (issue.goal) {
        final goal? => GoalButton(goal, onTap: () => frame.push(GoalPlace(desk.mac.id, goal.ref))),
        null => null,
      },
    );
  }

  /// The main one is last, under the thumb.
  List<Pill> _actions(IssueDesk desk) {
    if (desk.made case final made?) {
      return [
        Pill('Open the task', id: 'open-task', onTap: () => frame.replace(TaskPlace(desk.mac.id, made.ref))),
      ];
    }
    final isOff = desk.isBusy || Reading.of(desk.mac).whyNothingCanBeSent != null;
    return [
      if (desk.isOpen) ...[
        Pill(
          'Drop',
          id: 'drop',
          label: 'Drop, not worth doing',
          onTap: isOff ? null : () => desk.drop().ignore(),
        ),
        Pill(
          'Start',
          id: 'start',
          look: PillLook.main,
          glyph: Glyph.face,
          hint: asksForFace,
          onTap: isOff ? null : () => desk.start().ignore(),
        ),
      ] else if (desk.canReopen)
        Pill('Reopen', id: 'reopen', onTap: isOff ? null : () => desk.reopen().ignore()),
    ];
  }
}

class _Body extends StatelessWidget {
  const _Body(this.issue, this.desk);

  final Issue issue;
  final IssueDesk desk;

  @override
  Widget build(BuildContext context) {
    Widget text(String text, String field) =>
        FoldedText(text, mac: desk.mac, of: issue.ref, field: field, isCut: issue.cut.contains(field));
    final happens = (issue.detail ?? '').isEmpty
        ? null
        : PageSection(id: 'detail', title: 'What happens', child: text(issue.detail!, 'detail'));
    final others = [
      if (issue.said case final said? when said.isNotEmpty)
        PageSection(id: 'said', title: 'What it said', child: SunkenText(said, isCode: true)),
      if (issue.how case final how? when how.isNotEmpty)
        PageSection(id: 'how', title: 'Suggested fix', child: text(how, 'how')),
    ];
    return TwoColumns(first: [?happens], second: others);
  }
}
