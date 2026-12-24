import 'dart:async';
import 'dart:math';

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../models/later.dart' show IdeaState, IssueKind;
import '../models/json.dart' show wordOf;
import '../parts/buttons.dart';
import '../parts/notice.dart';
import '../parts/rows.dart';
import '../parts/sheet.dart';
import '../parts/word_field.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../work/issue_look.dart';
import '../work/look.dart';
import '../work/searching.dart';
import 'ideas/idea_page.dart';
import 'releases/releases_page.dart';
import 'work/backlog_page.dart';
import 'work/goal_page.dart';
import 'work/issue_page.dart';
import 'work/task_page.dart';
import 'work/work_rows.dart';

/// A search over the page it was opened from.
class SearchPlace extends Place {
  SearchPlace({MacStore? only, Place? over, FrameTab? on, this._words = ''})
    : _only = only?.id,
      _first = switch (over) {
        BacklogPlace() || IssuePlace() => SearchGroup.issue,
        IdeaPlace() => SearchGroup.idea,
        null when on == FrameTab.ideas => SearchGroup.idea,
        _ => null,
      },
      _isFromReleases = over is ReleasesPlace;

  /// The Mac it starts on.
  final String? _only;
  final String _words;

  /// The kind that was looked at.
  final SearchGroup? _first;
  final bool _isFromReleases;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => SearchPage(this);
}

class SearchPage extends StatefulWidget {
  const SearchPage(this.place, {super.key});

  final SearchPlace place;

  @override
  State<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends State<SearchPage> {
  static const _few = 4, _step = 24, _quiet = Duration(milliseconds: 500);

  late final _words = TextEditingController(text: widget.place._words);
  final _focus = FocusNode();
  Searching? _search;
  Timer? _saying;
  String? _said;

  /// How many more of a kind the owner asked for.
  final _more = <SearchGroup, int>{};

  /// The one kind that shows. Null for all of them.
  SearchGroup? _kind;

  /// The Mac this search is on. The page underneath keeps its own.
  late var _only = widget.place._only;

  @override
  void initState() {
    super.initState();
    _words.addListener(_typed);
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted && _words.text.isEmpty) _focus.requestFocus();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _search ??= Searching(Frame.of(context).settings)
      ..addListener(_sayLater)
      ..find(_words.text);
    _follow();
  }

  @override
  void dispose() {
    _saying?.cancel();
    _search?.dispose();
    _words.dispose();
    _focus.dispose();
    super.dispose();
  }

  MacStore? get _one => switch (_only) {
    final id? => Frame.read(context).macs[id],
    null => null,
  };

  List<MacStore> get _macs => switch (_one) {
    final one? => [one],
    null => Frame.read(context).macs.all,
  };

  void _follow() => _search!.follow([..._macs]);

  void _typed() {
    _more.clear();
    _search?.find(_words.text);
  }

  void _on(MacStore? mac) {
    setState(() => _only = mac?.id);
    _follow();
  }

  void _show(SearchGroup? kind) {
    setState(() {
      _kind = kind;
      _more.clear();
    });
    _sayLater();
  }

  /// The kinds that show, the one that was looked at first.
  List<SearchGroup> get _groups => switch (_kind) {
    final kind? => [kind],
    null => SearchGroup.from(widget.place._first),
  };

  /// Nothing was found of what shows.
  bool get _isEmpty => _groups.every((group) => _search!.found[group]?.isEmpty ?? true);

  /// What was found, once the typing stops.
  void _sayLater() {
    _saying?.cancel();
    _saying = Timer(_quiet, () {
      final search = _search!, words = search.words;
      if (!mounted || search.isLooking || words == null) return;
      final said = _isEmpty
          ? _none(words)
          : [
              for (final group in _groups)
                if (search.found[group] case final list? when list.isNotEmpty) '${list.length} in ${group.title}',
            ].join(', ');
      if (said == _said) return;
      _said = said;
      SemanticsService.sendAnnouncement(View.of(context), said, Directionality.of(context)).ignore();
    });
  }

  String _none(String words) => 'Nothing ${_kind == null ? '' : 'in ${_kind!.title} '}matches “$words”${switch (_one) {
    final one? when Frame.read(context).macs.all.length > 1 => ' on ${one.name}',
    _ => '',
  }}';

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), room = Room.of(context), search = _search!;
    final only = _one, isMany = frame.macs.all.length > 1;
    final macs = MacsButton(only: only, choose: _on);
    final isBeside = room.isShort && !room.isLargeText;
    return ListenableBuilder(
      listenable: search,
      builder: (context, _) => PageFrame(
        id: 'search',
        title: 'Search',
        isMain: true,
        leave: Leave.back,
        hasSearch: false,
        macs: _macs,
        offersTailscale: false,
        refresh: search.words == null ? null : search.again,
        lead: ListenableBuilder(
          listenable: _words,
          builder: (_, _) => WordField(
            id: 'search-words',
            label: 'Search goals, tasks, backlog and ideas',
            hint: room.isLargeText && !room.isShort ? 'Search' : 'Goals, tasks, backlog, ideas',
            words: _words,
            focus: _focus,
            glyph: Glyph.search,
            action: TextInputAction.search,
            isPlain: true,
            trailing: _words.text.isEmpty
                ? null
                : GlyphButton(
                    Glyph.no,
                    id: 'search-clear',
                    label: 'Clear',
                    size: 20,
                    onTap: () {
                      _words.clear();
                      _focus.requestFocus();
                    },
                  ),
          ),
        ),
        trailing: isMany && isBeside ? macs : null,
        head: _head(isMany && !isBeside ? macs : null),
        slivers: _slivers(context, frame, search),
      ),
    );
  }

  /// The Macs when there are more, and the kinds. On its side, the keyboard leaves no height for kinds nobody chose.
  Widget? _head(Widget? macs) {
    final hasKinds = _kind != null || !_isTight(context);
    if (macs == null && !hasKinds) return null;
    return Builder(
      builder: (context) {
        final room = Room.of(context);
        return Padding(
          padding: const EdgeInsets.only(top: Space.inside, bottom: Space.related),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            spacing: Space.related,
            children: [
              if (macs != null)
                Padding(
                  padding: EdgeInsets.only(left: room.left, right: room.right),
                  child: macs,
                ),
              if (hasKinds)
                // The page would take a sideways swipe for a scroll, and close the keyboard.
                NotificationListener<ScrollNotification>(
                  onNotification: (_) => true,
                  child: SingleChildScrollView(
                    scrollDirection: Axis.horizontal,
                    padding: EdgeInsets.only(left: room.left, right: room.right),
                    child: Row(
                      spacing: Space.related,
                      children: [
                        ChoiceChip('All', id: 'show-all', isChosen: _kind == null, onTap: () => _show(null)),
                        for (final group in SearchGroup.values)
                          ChoiceChip(
                            group.title,
                            id: 'show-${group.id}',
                            isChosen: _kind == group,
                            onTap: () => _show(group),
                          ),
                      ],
                    ),
                  ),
                ),
            ],
          ),
        );
      },
    );
  }

  List<Widget> _slivers(BuildContext context, Frame frame, Searching search) {
    final words = search.words;
    if (words == null) {
      if (search.isLooking) {
        return [
          SliverToBoxAdapter(
            child: Semantics(label: 'Searching', container: true, child: const SkeletonRows()),
          ),
        ];
      }
      final recent = search.recent;
      if (_words.text.trim().length >= 2 || recent.isEmpty) return const [];
      return [
        SliverToBoxAdapter(
          child: Semantics(
            identifier: 'search-recent',
            container: true,
            explicitChildNodes: true,
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const GroupHeading('Recent'),
                for (final (place, one) in recent.indexed)
                  Choice(
                    one,
                    id: 'recent-$place',
                    glyph: Glyph.clock,
                    onTap: () => _words.value = TextEditingValue(
                      text: one,
                      selection: TextSelection.collapsed(offset: one.length),
                    ),
                  ),
              ],
            ),
          ),
        ),
      ];
    }
    return [
      if (search.silent.isNotEmpty)
        SliverToBoxAdapter(
          child: InSides(
            more: const EdgeInsets.only(top: Space.related),
            child: Notice(
              'Not searched: ${search.silent.join(', ')}.',
              id: 'not-searched',
              tone: Tone.idle,
              actions: [LinkWords('Try again', id: 'search-again', onTap: () => search.again().ignore())],
            ),
          ),
        ),
      if (!_isEmpty)
        for (final group in _groups)
          ..._group(context, frame, group, search.found[group] ?? const [])
      else if (!search.isLooking && !search.isUnknown)
        SliverToBoxAdapter(child: _nothing(context, frame, words)),
    ];
  }

  List<Widget> _group(BuildContext context, Frame frame, SearchGroup group, List<Found> all) {
    if (all.isEmpty) return const [];
    final asked = _more[group] ?? 0, isTight = _isTight(this.context), isAlone = _kind != null;
    final isFirst = !_groups
        .takeWhile((one) => one != group)
        .any((one) => _search!.found[one]?.isNotEmpty ?? false);
    final shown = min(all.length, min(Searching.most, isAlone ? (asked + 1) * _step : asked == 0 ? _few : asked * _step));
    return [
      SliverToBoxAdapter(
        child: Semantics(
          identifier: 'search-${group.id}',
          container: true,
          // The chip that's on names it already.
          child: isAlone
              ? const SizedBox(height: Space.related)
              : GroupHeading(group.title, above: isTight && isFirst ? Space.related : Space.group),
        ),
      ),
      SliverList.builder(
        itemCount: shown,
        itemBuilder: (context, place) {
          final one = all[place];
          return Semantics(
            key: ValueKey('${one.mac.id} ${one.hit.id}'),
            identifier: 'mac-${one.mac.id}',
            container: true,
            explicitChildNodes: true,
            child: _row(frame, one, isTight: isTight),
          );
        },
      ),
      if (shown < all.length && shown < Searching.most)
        SliverToBoxAdapter(
          child: RowsLink(
            'Show more',
            id: 'more-${group.id}',
            onTap: () => setState(() => _more[group] = asked + 1),
          ),
        ),
    ];
  }

  /// On its side with the keyboard up, there's height for a line or two.
  bool _isTight(BuildContext context) {
    final room = Room.of(context);
    return room.isShort && !room.isLargeText && MediaQuery.viewInsetsOf(context).bottom > 0;
  }

  Widget _row(Frame frame, Found one, {required bool isTight}) {
    final hit = one.hit, look = one.look, ref = hit.ref ?? '';
    final (id, place) = switch (one.group) {
      SearchGroup.goal => ('goal', GoalPlace(one.mac.id, ref)),
      SearchGroup.task => ('task', TaskPlace(one.mac.id, ref)),
      SearchGroup.issue => ('issue', IssuePlace(one.mac.id, ref)),
      SearchGroup.idea => ('idea', IdeaPlace(one.mac.id, ref)),
    };
    final where = [?hit.project, ?frame.nameOf(one.mac)].join(' · ');
    final goal = one.group == SearchGroup.task ? hit.goal?.name : null;
    return ItemRow(
      id: '$id-$ref',
      isOneLine: isTight,
      glyph: look.glyph,
      tone: look.tone,
      title: hit.title,
      about: About(look.words, tone: look.tone, rest: goal, where: goal == null ? where : null),
      where: goal == null ? null : where,
      onTap: () {
        _search!.keep();
        _focus.unfocus();
        frame.push(place);
      },
    );
  }

  Widget _nothing(BuildContext context, Frame frame, String words) {
    final isVersion = RegExp(r'^v\d|^\d+\.\d', caseSensitive: false).hasMatch(words);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        QuietBlock(_none(words), id: 'search-none'),
        if (_one != null && frame.macs.all.length > 1)
          InSides(
            more: const EdgeInsets.only(bottom: Space.gutter),
            child: Align(
              alignment: Alignment.centerLeft,
              child: Pill('Search every Mac', id: 'search-every-mac', isSmall: true, onTap: () => _on(null)),
            ),
          ),
        if (_search!.isEmpty && (isVersion || widget.place._isFromReleases))
          Choice(
            'Look in Releases',
            id: 'search-releases',
            glyph: Glyph.releases,
            leads: true,
            onTap: () => frame.push(const ReleasesPlace()),
          ),
      ],
    );
  }
}

extension on Found {
  /// The board's search says no more than one word about each.
  Look get look => switch (group) {
    SearchGroup.goal => switch (hit.state) {
      'done' => (words: 'Done', glyph: Glyph.tick, tone: Tone.done),
      'archived' => (words: 'Archived', glyph: Glyph.goals, tone: Tone.idle),
      _ => (words: 'Open', glyph: Glyph.goals, tone: Tone.idle),
    },
    SearchGroup.task => switch (hit.state) {
      'done' => (words: 'Done', glyph: Glyph.tick, tone: Tone.done),
      'failed' => (words: 'Failed', glyph: Glyph.stop, tone: Tone.failed),
      'working' => (words: 'Working', glyph: Glyph.work, tone: Tone.working),
      'needs' || 'needs_you' => (words: 'Needs you', glyph: Glyph.question, tone: Tone.needs),
      'queued' => (words: 'Queued', glyph: Glyph.hour, tone: Tone.idle),
      _ => (words: 'Planned', glyph: Glyph.ring, tone: Tone.idle),
    },
    SearchGroup.issue => switch (hit.issueKind ?? IssueKind.unknown) {
      final kind => (words: isOpen ? kind.title : 'Closed', glyph: kind.glyph, tone: Tone.plain),
    },
    SearchGroup.idea => switch (wordOf(IdeaState.values, hit.state, IdeaState.unknown)) {
      IdeaState.reported => (words: 'Report ready', glyph: Glyph.ideas, tone: Tone.needs),
      IdeaState.digging => (words: 'Researching', glyph: Glyph.ideas, tone: Tone.working),
      IdeaState.planned => (words: 'Planned', glyph: Glyph.ideas, tone: Tone.idle),
      IdeaState.shelved => (words: 'Shelved', glyph: Glyph.ideas, tone: Tone.idle),
      IdeaState.dropped => (words: 'Dropped', glyph: Glyph.ideas, tone: Tone.idle),
      IdeaState.new_ || IdeaState.unknown => (words: 'Not looked into', glyph: Glyph.ideas, tone: Tone.idle),
    },
  };
}
