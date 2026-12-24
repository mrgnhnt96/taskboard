import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/releases.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/each_minute.dart';
import '../../parts/goal_thread.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../releases/cut.dart';
import '../../releases/release_desk.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/palette.dart';
import '../../theme/said.dart';
import '../../theme/type_style.dart';
import '../work/folded_text.dart';
import '../work/two_columns.dart';
import 'cut_page.dart';
import 'work_list.dart';

/// One release, from waiting to out.
class ReleasePlace extends Place {
  const ReleasePlace(this.mac, {this.project, this.ref, this.name}) : assert(ref != null || name != null);

  @override
  final String mac;

  /// An alert names only the release.
  final String? project;
  @override
  final String? ref;
  final String? name;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _ReleasePage(this, key: ValueKey('$mac $project $ref $name'));
}

class _ReleasePage extends StatefulWidget {
  const _ReleasePage(this.place, {super.key});

  final ReleasePlace place;

  @override
  State<_ReleasePage> createState() => _ReleasePageState();
}

class _ReleasePageState extends State<_ReleasePage> {
  late Frame _frame;
  ReleaseDesk? _desk;

  ReleasePlace get _place => widget.place;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _frame = Frame.of(context);
    final mac = _frame.macs[_place.mac];
    if (mac == null || identical(mac, _desk?.mac)) return;
    _desk?.dispose();
    _desk = ReleaseDesk(mac, _frame, _place, project: _place.project, ref: _place.ref, name: _place.name);
  }

  @override
  void dispose() {
    _desk?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => switch (_desk) {
    final desk? => ListenableBuilder(listenable: desk, builder: (context, _) => _page(desk)),
    null => const PageFrame(
      id: 'release',
      title: 'Release',
      leave: Leave.back,
      slivers: [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
    ),
  };

  Widget _page(ReleaseDesk desk) {
    final cut = desk.cut;
    return PageFrame(
      id: 'release',
      title: cut?.name ?? _place.name ?? 'Release',
      tone: cut?.state.tone ?? Tone.plain,
      leave: Leave.back,
      macs: [desk.mac],
      head: cut == null ? null : _head(desk, cut),
      refresh: desk.refresh,
      notice: cut == null ? null : _notice(desk, cut),
      actions: cut == null ? const [] : _actions(desk, cut),
      slivers: [
        SliverToBoxAdapter(
          child: switch (cut) {
            final cut? => _Body(desk, cut),
            null when desk.isGone => const QuietBlock(
              'It isn’t being cut any more',
              text: 'It was cancelled, or taken off the list.',
              id: 'gone',
            ),
            // Nothing is read until the Mac is back, and the banner says why.
            null when desk.mac.isGone => const QuietBlock('Nothing read yet', id: 'unread'),
            null when desk.isUnreadable => Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                const QuietBlock('This release can’t be read.', id: 'trouble'),
                InSides(
                  child: LinkWords(
                    'Try again',
                    id: 'read-again',
                    isFlush: true,
                    onTap: () => desk.refresh().ignore(),
                  ),
                ),
              ],
            ),
            null => const SkeletonRows(count: 3),
          },
        ),
      ],
    );
  }

  Widget _head(ReleaseDesk desk, Cut cut) => EachMinute(
    builder: (context, now) => PageHead(
      title: cut.name,
      state: cut.words(now: now),
      glyph: cut.state.glyph,
      tone: cut.state.tone,
      about: [cut.project, ?_frame.nameOf(desk.mac)].join(' · '),
      under: switch (cut.state) {
        CutState.building => GoalThread(const [Segment.running], tone: cut.state.tone),
        CutState.waiting => _Waits(cut),
        _ => null,
      },
    ),
  );

  Widget? _notice(ReleaseDesk desk, Cut cut) {
    final isAsked = cut.state == CutState.waiting || cut.state == CutState.failed;
    if (isAsked) {
      if (Reading.of(desk.mac).whyNothingCanBeSent case final why?) {
        return Notice(why, id: 'cannot-send', tone: Tone.idle);
      }
    }
    return switch (desk.deed.failure) {
      final failure? => Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (failure.canTryAgain)
            LinkWords(
              failure.act.again,
              id: 'again',
              onTap: desk.deed.doing != null ? null : () => desk.deed.again().ignore(),
            ),
        ],
      ),
      null => null,
    };
  }

  /// The main one is last, under the thumb.
  List<Pill> _actions(ReleaseDesk desk, Cut cut) {
    final isOff = desk.deed.doing != null || Reading.of(desk.mac).whyNothingCanBeSent != null;
    final build = switch (cut.runUrl) {
      final url? => _link('Open the build', 'open-build', url),
      null => null,
    };
    return switch (cut.state) {
      CutState.waiting => [
        Pill('Cancel the cut', id: 'cancel-cut', onTap: isOff ? null : () => desk.cancel().ignore()),
      ],
      CutState.building => [?build],
      CutState.failed => [
        ?build,
        Pill(
          'Cut again',
          id: 'cut-again',
          look: PillLook.main,
          onTap: isOff
              ? null
              : () => _frame.push(CutPlace(desk.mac.id, project: cut.project, again: (name: cut.name, notes: cut.notes))),
        ),
      ],
      CutState.out || CutState.made => switch (cut.pageUrl) {
        final url? => [_link('Open its page', 'open-page', url)],
        null => [?build],
      },
    };
  }

  static Pill _link(String words, String id, String url) =>
      Pill(words, id: id, glyph: Glyph.leaves, hint: 'Opens the browser', onTap: () => Phone.open(url).ignore());
}

/// How far each goal is that it waits for.
class _Waits extends StatelessWidget {
  const _Waits(this.cut);

  final Cut cut;

  static List<Segment> _segments(ReleaseWaitsFor one) => [
    for (var i = 0; i < one.total!; i++) i < (one.done ?? 0) ? Segment.done : Segment.waiting,
  ];

  @override
  Widget build(BuildContext context) {
    final goals = [for (final one in cut.after) if ((one.total ?? 0) > 0) one], palette = Palette.of(context);
    if (goals.isEmpty) return const SizedBox.shrink();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        for (final one in goals) ...[
          GoalThread(_segments(one), tone: cut.state.tone),
          InSides(
            more: const EdgeInsets.symmetric(vertical: Space.related),
            child: Words(
              [
                // Its state says the name of the only one.
                if (cut.after.length > 1) one.title ?? one.ref,
                '${one.done ?? 0} of ${one.total} tasks',
              ].join(' · '),
              TypeStyle.meta,
              color: palette.prose,
            ),
          ),
        ],
      ],
    );
  }
}

class _Body extends StatelessWidget {
  const _Body(this.desk, this.cut);

  final ReleaseDesk desk;
  final Cut cut;

  @override
  Widget build(BuildContext context) {
    final prose = Palette.of(context).prose, contents = desk.contents;
    final about = [
      if (cut.why case final why? when why.isNotEmpty && cut.state == CutState.failed)
        PageSection(
          id: 'why',
          title: 'Why it failed',
          child: Said(why, TypeStyle.body, color: prose),
        ),
      if (cut.log.isNotEmpty)
        PageSection(id: 'log', title: 'Build output', child: _Log(cut)),
      if (cut.notes case final notes? when notes.isNotEmpty)
        PageSection(
          id: 'notes',
          title: 'Notes',
          child: Said(notes, TypeStyle.body, color: prose),
        ),
    ];
    return TwoColumns(
      first: about,
      second: [
        if (contents != null)
          ListenableBuilder(
            listenable: contents,
            builder: (context, _) => switch (contents.list) {
              final list when list.isLoaded && list.total == 0 => const SizedBox.shrink(),
              final list => PageSection(
                id: 'work',
                title: list.isLoaded ? changesWords(list.total) : 'Changes',
                child: WorkList(contents),
              ),
            },
          ),
      ],
    );
  }
}

/// The last lines its script said.
class _Log extends StatefulWidget {
  const _Log(this.cut);

  final Cut cut;

  @override
  State<_Log> createState() => _LogState();
}

class _LogState extends State<_Log> {
  static const _few = 4;
  var _isAll = false;

  @override
  Widget build(BuildContext context) {
    final log = widget.cut.log, isMore = !_isAll && log.length > _few;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        SunkenText((isMore ? log.sublist(log.length - _few) : log).join('\n'), isCode: true),
        if (isMore)
          LinkWords(
            'Show the last ${log.length} lines',
            id: 'show-log',
            isFlush: true,
            onTap: () => setState(() => _isAll = true),
          ),
      ],
    );
  }
}
