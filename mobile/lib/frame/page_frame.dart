import 'dart:math';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../parts/buttons.dart';
import '../parts/fact_line.dart';
import '../parts/measured.dart';
import '../parts/press.dart';
import '../parts/rows.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/said.dart';
import '../theme/type_style.dart';
import 'dock.dart';
import 'frame.dart';
import 'lost_banner.dart';
import 'scroll_area.dart';

/// How a page is left.
enum Leave { back, cancel }

/// Every page of the app: a bar, what it's about on the colour of its state, its contents, and what can be done.
///
/// It lays itself out for an iPhone on its side and for the largest text, keeps Search in its place, and says it when a
/// Mac is lost. What differs between pages is given to it, so a new screen never needs a frame of its own.
class PageFrame extends StatefulWidget {
  const PageFrame({
    super.key,
    required this.id,
    required this.title,
    required this.slivers,
    this.tone = Tone.plain,
    this.isMain = false,
    this.isForm = false,
    this.isRaised = false,
    this.keepsBar = false,
    this.leave,
    this.leaveLabel,
    this.onLeave,
    this.lead,
    this.line,
    this.lineIsTitle = false,
    this.trailing,
    this.head,
    this.macs = const [],
    this.offersTailscale = true,
    this.actions = const [],
    this.notice,
    this.instead,
    this.after,
    this.hasSearch = true,
    this.hasUndos = true,
    this.hasTabs = false,
    this.refresh,
    this.more,
    this.top,
    this.scroll,
    this.middle,
  });

  /// As in `goals`, for `page-goals` and `list-goals`.
  final String id;
  final String title;

  /// The contents, which are made as they come on the screen.
  final List<Widget> slivers;

  /// The state of what it's about. The bar and the head take its colour.
  final Tone tone;

  /// Its bar has the title in large letters, as a tab's does. Otherwise the title is in the head, and moves into the
  /// bar once that scrolled away.
  final bool isMain;

  /// It's written on: the bar stays, with [lead] in its middle, and the contents reach down to the actions.
  final bool isForm;

  /// A form that lies over the one that opened it.
  final bool isRaised;

  /// A form's bar stays on one line and in reach whatever the size of the letters. On a narrow screen its title is only
  /// read out then.
  final bool keepsBar;

  /// Null on a tab's own page.
  final Leave? leave;

  /// Where Back goes, for VoiceOver.
  final String? leaveLabel;

  /// Instead of closing the page.
  final VoidCallback? onLeave;

  /// Takes the place of the title: in a main bar where the owner types what to search for, in a form what it makes.
  final Widget? lead;

  /// Under a form's bar, as wide as the page. In a low screen it's in the bar.
  final Widget? line;

  /// The line says what the page is, so it takes the title's place in a low screen.
  final bool lineIsTitle;

  /// At the end of the bar.
  final Widget? trailing;

  /// Under the bar, on the same colour: a [PageHead], or a line of filters.
  final Widget? head;

  /// The Macs it shows. When one of them is lost, that's said under the head.
  final List<MacStore> macs;
  final bool offersTailscale;

  /// What can be done, the main one first.
  final List<Pill> actions;

  /// Why something can't be done, or wasn't. It's above the actions.
  final Widget? notice;

  /// In the place of the actions while there are none: what they wait for.
  final Widget? instead;

  /// Under the actions: where to go from here.
  final Widget? after;

  /// Not on a form.
  final bool hasSearch;
  final bool hasUndos;

  /// The tabs are over it, with Search between them and New.
  final bool hasTabs;
  final Future<void> Function()? refresh;

  /// Reads the next rows, when there are any, and says whether they came.
  final Future<bool> Function()? more;

  /// Brings the page back to its top each time it changes.
  final ValueNotifier<int>? top;

  /// Its own, for a page that goes to a part of itself.
  final ScrollController? scroll;

  /// In the bar, once the title scrolled away, instead of it.
  final Widget? middle;

  /// Under the clock and the bar, where the contents start once they scrolled.
  static double lidOf(BuildContext context) => switch (Room.of(context)) {
    Room(isShort: true, :final edges) => edges.top,
    Room(:final edges) => edges.top + 52,
  };

  @override
  State<PageFrame> createState() => _PageFrameState();
}

class _PageFrameState extends State<PageFrame> {
  final _own = ScrollController();
  late ScrollController _scroll = widget.scroll ?? _own;

  /// For a tab that isn't shown, so that a tap on the clock only moves the page that is.
  final _nothing = ScrollController();
  final _isTitleGone = ValueNotifier(false);
  final _pulled = ValueNotifier(0.0);
  final _barHeight = ValueNotifier(0.0);
  var _floating = 0.0;
  var _isReading = false;

  /// The next rows didn't come. Scrolling asks again.
  var _isStuck = false;

  @override
  void initState() {
    super.initState();
    _scroll.addListener(_scrolled);
    widget.top?.addListener(_toTop);
    _fill();
  }

  @override
  void didUpdateWidget(PageFrame old) {
    super.didUpdateWidget(old);
    if (old.scroll != widget.scroll) {
      _scroll.removeListener(_scrolled);
      _scroll = (widget.scroll ?? _own)..addListener(_scrolled);
    }
    _fill();
    if (old.top == widget.top) return;
    old.top?.removeListener(_toTop);
    widget.top?.addListener(_toTop);
  }

  @override
  void dispose() {
    widget.top?.removeListener(_toTop);
    _scroll.removeListener(_scrolled);
    _own.dispose();
    _nothing.dispose();
    _isTitleGone.dispose();
    _pulled.dispose();
    _barHeight.dispose();
    super.dispose();
  }

  void _scrolled() {
    _isTitleGone.value = _scroll.offset > 40;
    _pulled.value = max(0, -_scroll.offset);
  }

  void _toTop() {
    if (!_scroll.hasClients) return;
    Motion.isStill(context)
        ? _scroll.jumpTo(0)
        : _scroll.animateTo(0, duration: Motion.move.duration, curve: Motion.move.curve).ignore();
  }

  /// Reads on before the end is on the screen.
  bool _isNearEnd(ScrollMetrics metrics) {
    if (metrics.axis == Axis.vertical && metrics.extentAfter < 600) _readMore().ignore();
    return false;
  }

  /// Rows that end before the screen does leave nothing to scroll, so the next ones are read at once.
  void _fill() {
    if (widget.more == null || _isStuck) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || _isStuck || !_scroll.hasClients) return;
      // A tab's page under one that a notification opened isn't laid out before it's shown.
      if (_scroll.position.hasContentDimensions) _isNearEnd(_scroll.position);
    });
  }

  Future<void> _readMore() async {
    final more = widget.more;
    if (more == null || _isReading) return;
    _isReading = true;
    try {
      _isStuck = !await more();
    } finally {
      _isReading = false;
    }
  }

  /// There's something to say or do under the page.
  bool get _hasBar =>
      widget.actions.isNotEmpty || widget.notice != null || widget.instead != null || widget.after != null;

  void _leave() => (widget.onLeave ?? Frame.read(context).pop)();

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context), frame = Frame.of(context);
    final tint = _ground(palette);
    final isLow = room.isShort, isLarge = room.isLargeText;
    // In a low screen a bar would leave little of the page, and so would large letters.
    final isPinned = widget.isForm ? widget.keepsBar || !(isLow && isLarge) : !isLow && !(widget.isMain && isLarge);
    final searchIsAside = widget.hasSearch && !widget.hasTabs && isLow;
    final right = room.right + (!isLow ? 0 : widget.hasTabs ? Dock.railRoom : searchIsAside ? 68 : 0);
    final isBeside = isLow && !isLarge && !widget.isMain && widget.head != null;
    // A form keeps its actions in a low screen too, unless they'd fill it.
    final isFull = room.isFull, staysForm = widget.isForm && !isFull;
    final actionsAreUnder = _hasBar && !isFull && (!isLow || staysForm);
    final keyboard = MediaQuery.viewInsetsOf(context).bottom;
    // Search is at the end of the actions, above them with large letters, or alone.
    final searchFloats = widget.hasSearch && !widget.hasTabs && (!actionsAreUnder || isLarge) && keyboard == 0;
    final (:main, :rest) = _split(widget.actions);
    // It would hide the words that are written, so there it comes after them.
    final mainFloats = isFull && widget.line == null;

    final bar = isBeside ? _besideBar(room, right) : _bar(room, right);
    final page = Column(
      children: [
        Expanded(
          child: Stack(
            children: [
              // Pulled down, the colour goes on above the head: under a pinned bar, which stays, or above one that comes
              // along.
              ListenableBuilder(
                listenable: Listenable.merge([_pulled, _barHeight]),
                builder: (_, _) {
                  final pulled = _pulled.value;
                  return ColoredBox(
                    key: const ValueKey('pulled'),
                    color: tint,
                    child: SizedBox(
                      height: pulled > 0 && isPinned ? pulled + _barHeight.value : pulled,
                      width: double.infinity,
                    ),
                  );
                },
              ),
              Positioned.fill(
                child: _refreshing(
                  isPinned ? room.edges.top + 52 : room.edges.top,
                  NotificationListener<ScrollMetricsNotification>(
                    onNotification: (now) => _isNearEnd(now.metrics),
                    child: NotificationListener<ScrollUpdateNotification>(
                      onNotification: (now) => _isNearEnd(now.metrics),
                      child: ScrollArea(
                        id: 'list-${widget.id}',
                        controller: _scroll,
                        child: CustomScrollView(
                          controller: _scroll,
                          keyboardDismissBehavior: ScrollViewKeyboardDismissBehavior.onDrag,
                          physics: const AlwaysScrollableScrollPhysics(),
                          slivers: [
                            isPinned
                                ? PinnedHeaderSliver(
                                    child: Measured(onHeight: (height) => _barHeight.value = height, child: bar),
                                  )
                                : SliverToBoxAdapter(child: bar),
                            SliverToBoxAdapter(child: _head(tint, isBeside: isBeside)),
                            ...widget.slivers,
                            if (_hasBar && !actionsAreUnder && !isBeside)
                              SliverToBoxAdapter(child: _under(isLarge && widget.line == null ? rest : widget.actions)),
                            if (!staysForm)
                              SliverToBoxAdapter(child: SizedBox(height: _tail(context, room, main, searchFloats))),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              ),
              // Without a bar the page would run on behind the clock.
              if (!isPinned)
                Positioned(
                  top: 0,
                  left: 0,
                  right: 0,
                  height: room.edges.top,
                  child: ColoredBox(color: tint),
                ),
              if (!widget.hasTabs)
                Positioned(
                  left: 0,
                  right: 0,
                  bottom: 0,
                  child: Measured(
                    onHeight: (height) => setState(() => _floating = height),
                    child: _Floats(
                      undos: widget.hasUndos ? UndoBars(frame) : const SizedBox.shrink(),
                      isEmpty: !widget.hasUndos || frame.undos.isEmpty,
                      right: right,
                      isOverActions: actionsAreUnder,
                      search: searchFloats && !isLow ? const SearchButton() : null,
                      main: mainFloats ? main : null,
                    ),
                  ),
                ),
              if (searchIsAside && keyboard == 0)
                Positioned(
                  right: room.right,
                  bottom: max(Space.item, room.edges.bottom),
                  child: const SearchButton(),
                ),
            ],
          ),
        ),
        if (actionsAreUnder)
          _ActionBar(
            widget.actions,
            notice: widget.notice,
            instead: widget.instead,
            after: widget.after,
            search: widget.hasSearch && !widget.hasTabs && !isLarge && keyboard == 0,
            isOverKeyboard: keyboard > 0,
          ),
      ],
    );

    final isShown = TickerMode.valuesOf(context).enabled;
    return AnnotatedRegion<SystemUiOverlayStyle>(
      value: MediaQuery.platformBrightnessOf(context) == Brightness.dark
          ? SystemUiOverlayStyle.light
          : SystemUiOverlayStyle.dark,
      child: Semantics(
        identifier: 'page-${widget.id}',
        container: true,
        explicitChildNodes: true,
        // The scrub gesture of VoiceOver.
        onDismiss: widget.leave == null ? null : _leave,
        child: PrimaryScrollController(
          controller: isShown ? _scroll : _nothing,
          child: Scaffold(
            backgroundColor: widget.isRaised ? palette.raised : palette.surface,
            body: DefaultTextStyle(
              style: TypeStyle.body.on(palette.text),
              child: Sides(left: room.left, right: right, child: page),
            ),
          ),
        ),
      ),
    );
  }

  Widget _refreshing(double from, Widget list) => switch (widget.refresh) {
    null => list,
    final refresh => RefreshIndicator.adaptive(
      onRefresh: refresh,
      edgeOffset: from,
      elevation: 0,
      color: Palette.of(context).text,
      backgroundColor: Palette.of(context).raised,
      child: list,
    ),
  };

  /// What the last row has to clear.
  double _tail(BuildContext context, Room room, Pill? main, bool searchFloats) {
    if (widget.hasTabs) return room.hasRail ? max(Space.group, room.edges.bottom) + _railUndos(context) : DockRoom.of(context);
    if (room.isShort || room.isFull) return max(Space.group, room.edges.bottom) + _floating;
    if (_hasBar) return max(Space.group, _floating);
    return max(max(Space.group, room.edges.bottom), _floating);
  }

  double _railUndos(BuildContext context) => DockRoom.of(context);

  static ({Pill? main, List<Pill> rest}) _split(List<Pill> actions) {
    final main = actions.where((pill) => pill.look == PillLook.main).firstOrNull;
    return (
      main: main,
      rest: [
        for (final pill in actions)
          if (pill != main) pill,
      ],
    );
  }

  Widget? get _leaving => switch (widget.leave) {
    null => null,
    Leave.back => Transform.translate(
      offset: const Offset(-Space.related, 0),
      child: GlyphButton(Glyph.back, id: 'back', label: widget.leaveLabel ?? 'Back', onTap: _leave),
    ),
    Leave.cancel => Transform.translate(
      offset: const Offset(-Space.related, 0),
      child: LinkWords('Cancel', id: 'cancel', isInBar: true, color: Palette.of(context).text, onTap: _leave),
    ),
  };

  /// The colour under the bar and the head.
  Color _ground(Palette palette) => widget.isRaised
      ? palette.raised
      : widget.isForm
      ? palette.surface
      : palette.shades(widget.tone).tint;

  /// VoiceOver goes to the title when the page opens.
  Widget _title(Widget words) => Semantics(
    identifier: 'title',
    container: true,
    header: true,
    namesRoute: true,
    child: words,
  );

  Widget _tinted({required EdgeInsets padding, required Widget child, double least = 0}) => AnimatedContainer(
    duration: Motion.recolour.duration,
    curve: Motion.recolour.curve,
    color: _ground(Palette.of(context)),
    constraints: BoxConstraints(minHeight: least, minWidth: double.infinity),
    padding: padding,
    child: child,
  );

  Widget _bar(Room room, double right) {
    final palette = Palette.of(context);
    final top = room.isShort ? max(room.edges.top, Space.related) : room.edges.top;
    if (widget.isForm) {
      final lead = _title(widget.lead ?? Words(widget.title, TypeStyle.strong, color: palette.text, most: 22));
      if (room.isShort && !room.isLargeText && widget.line != null) {
        return _tinted(
          least: top + 52,
          padding: EdgeInsets.only(left: room.left, right: right, top: top, bottom: Space.inside),
          child: Row(
            spacing: Space.related,
            children: [
              ?_leaving,
              if (!widget.lineIsTitle) lead,
              Expanded(child: widget.lineIsTitle ? _title(widget.line!) : widget.line!),
              ?widget.trailing,
            ],
          ),
        );
      }
      final hasTrailing = widget.trailing != null && !(room.isFull && widget.line != null);
      return _tinted(
        least: top + 52,
        padding: EdgeInsets.only(left: room.left, right: right, top: top),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            // Large letters take a second line.
            if (room.isLargeText && !widget.keepsBar)
              Wrap(
                alignment: hasTrailing ? WrapAlignment.spaceBetween : WrapAlignment.start,
                crossAxisAlignment: WrapCrossAlignment.center,
                spacing: Space.inside,
                children: [?_leaving, lead, if (hasTrailing) widget.trailing!],
              )
            else
              ConstrainedBox(
                constraints: const BoxConstraints(minHeight: 52),
                child: Row(
                  children: [
                    Expanded(child: Align(alignment: Alignment.centerLeft, child: _leaving)),
                    if (room.isLargeText && MediaQuery.sizeOf(context).width < 600)
                      Semantics(
                        identifier: 'title',
                        container: true,
                        header: true,
                        namesRoute: true,
                        label: widget.title,
                        child: const SizedBox.square(dimension: 1),
                      )
                    else
                      lead,
                    Expanded(child: Align(alignment: Alignment.centerRight, child: widget.trailing)),
                  ],
                ),
              ),
            if (widget.line case final line?)
              Padding(padding: const EdgeInsets.only(bottom: Space.inside), child: line),
            // The bar scrolls away here, and this has to stay in reach: it's right above what's written.
            if (widget.trailing case final trailing? when !hasTrailing)
              Align(alignment: Alignment.centerRight, child: trailing),
          ],
        ),
      );
    }
    if (widget.isMain) {
      final title = _title(Words(widget.title, TypeStyle.headline, color: palette.text));
      return _tinted(
        least: top + 52,
        padding: EdgeInsets.only(left: room.left, right: right, top: top, bottom: Space.inside),
        child: Row(
          children: [
            ?_leaving,
            Expanded(
              child: switch ((widget.lead, widget.trailing)) {
                (final lead?, final trailing?) => Row(
                  spacing: Space.related,
                  children: [Expanded(child: lead), trailing],
                ),
                (final lead?, null) => lead,
                (null, final trailing?) => Wrap(
                  alignment: WrapAlignment.spaceBetween,
                  crossAxisAlignment: WrapCrossAlignment.center,
                  spacing: Space.related,
                  children: [title, trailing],
                ),
                (null, null) => title,
              },
            ),
          ],
        ),
      );
    }
    return _tinted(
      least: top + 52,
      padding: EdgeInsets.only(left: room.left, right: right, top: top),
      child: SizedBox(
        height: 52,
        child: Row(
          spacing: Space.related,
          children: [
            ?_leaving,
            Expanded(
              child: ValueListenableBuilder(
                valueListenable: _isTitleGone,
                builder: (_, isGone, middle) => ExcludeSemantics(
                  // The title is read out in the head already.
                  excluding: !isGone || widget.middle == null,
                  child: IgnorePointer(
                    ignoring: !isGone,
                    child: AnimatedOpacity(opacity: isGone ? 1 : 0, duration: Motion.fade.duration, child: middle),
                  ),
                ),
                child:
                    widget.middle ?? Words(widget.title, TypeStyle.strong, color: palette.text, maxLines: 1, most: 22),
              ),
            ),
            ?widget.trailing,
          ],
        ),
      ),
    );
  }

  /// On its side there's no room for the title under the bar, nor for the actions under the page: Back, the title and
  /// the actions stand beside each other, and scroll away together.
  Widget _besideBar(Room room, double right) => _tinted(
    padding: EdgeInsets.only(top: max(room.edges.top, Space.related)),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Padding(
          padding: EdgeInsets.only(left: room.left, right: right),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              ?_leaving,
              Expanded(
                child: Sides(
                  left: Space.inside,
                  right: Space.group,
                  child: switch (widget.head!) {
                    PageHead(:final words) => words,
                    final head => head,
                  },
                ),
              ),
              if (widget.actions.isEmpty && widget.instead == null && widget.after == null)
                ?widget.trailing
              else
                SizedBox(
                  width: 300,
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.end,
                    children: [
                      if (widget.trailing case final trailing?)
                        Padding(
                          padding: const EdgeInsets.only(bottom: Space.item),
                          child: trailing,
                        ),
                      if (widget.actions.isNotEmpty) ButtonRow(widget.actions) else ?widget.instead,
                      ?widget.after,
                      const SizedBox(height: Space.gutter),
                    ],
                  ),
                ),
            ],
          ),
        ),
        if (widget.head case PageHead(:final under?)) under,
      ],
    ),
  );

  /// What goes on the colour under the bar.
  Widget _head(Color tint, {required bool isBeside}) {
    final notice = isBeside ? widget.notice : null;
    final lost = LostBanner(widget.macs, on: widget.tone, offersTailscale: widget.offersTailscale);
    return _tinted(
      padding: EdgeInsets.zero,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (widget.isMain) lost,
          if (!isBeside) ?widget.head,
          if (notice != null)
            Builder(
              builder: (context) => Padding(
                padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.related),
                child: notice,
              ),
            ),
          // A main page's head is its filters.
          if (!widget.isMain) lost,
        ],
      ),
    );
  }

  /// The actions after the contents.
  Widget _under(List<Pill> actions) => Builder(
    builder: (context) => Padding(
      padding: Sides.of(context) + const EdgeInsets.only(top: Space.group),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.item,
        children: [
          ?widget.notice,
          if (actions.isNotEmpty)
            Align(
              alignment: Alignment.centerRight,
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: Measure.bar),
                child: ButtonRow(actions),
              ),
            )
          else
            ?widget.instead,
          ?widget.after,
        ],
      ),
    ),
  );
}

/// What floats over the end of a page: what can be undone, and Search or the main action.
class _Floats extends StatelessWidget {
  const _Floats({
    required this.undos,
    required this.isEmpty,
    required this.right,
    required this.isOverActions,
    required this.search,
    required this.main,
  });

  final Widget undos;

  /// There's nothing to undo.
  final bool isEmpty;
  final double right;
  final bool isOverActions;
  final Widget? search;
  final Pill? main;

  @override
  Widget build(BuildContext context) {
    final room = Room.of(context), end = search ?? main;
    if (isEmpty && end == null) return const SizedBox.shrink();
    return Padding(
      padding: EdgeInsets.fromLTRB(
        room.left,
        Space.related,
        right,
        isOverActions
            ? (end == null ? 0 : Space.item)
            : room.isShort
            ? max(Space.item, room.edges.bottom)
            : room.bottom,
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          undos,
          if (end != null) Align(alignment: Alignment.centerRight, child: end),
        ],
      ),
    );
  }
}

/// What can be done, under the page and always there.
class _ActionBar extends StatelessWidget {
  const _ActionBar(
    this.actions, {
    required this.notice,
    required this.instead,
    required this.after,
    required this.search,
    required this.isOverKeyboard,
  });

  final List<Pill> actions;
  final Widget? notice;
  final Widget? instead;
  final Widget? after;
  final bool search;
  final bool isOverKeyboard;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), room = Room.of(context);
    final under = isOverKeyboard ? 0.0 : room.edges.bottom;
    return Container(
      decoration: BoxDecoration(
        color: palette.surface,
        border: Border(top: BorderSide(color: palette.divider)),
      ),
      padding: EdgeInsets.fromLTRB(
        room.left,
        room.isShort ? Space.related : Space.item,
        room.right,
        max(Space.item, under),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.item,
        children: [
          ?notice,
          if (search || actions.isNotEmpty || instead != null)
            Row(
              crossAxisAlignment: CrossAxisAlignment.end,
              spacing: Space.related,
              children: [
                Expanded(
                  child: actions.isEmpty
                      ? instead ?? const SizedBox.shrink()
                      : Align(
                          alignment: Alignment.centerRight,
                          heightFactor: 1,
                          child: ConstrainedBox(
                            constraints: const BoxConstraints(maxWidth: Measure.bar),
                            child: ButtonRow(actions),
                          ),
                        ),
                ),
                if (search) const SearchButton(size: Measure.button),
              ],
            ),
          ?after,
        ],
      ),
    );
  }
}

/// What a page is about: its state in words, its title, and the one line under it.
class PageHead extends StatelessWidget {
  const PageHead({
    super.key,
    required this.title,
    this.type = TypeStyle.headline,
    this.state,
    this.glyph,
    this.tone = Tone.plain,
    this.prose,
    this.about,
    this.aboutLink,
    this.under,
    this.isLive = false,
    this.count,
    this.onState,
    this.link,
  }) : assert(aboutLink == null || (about != null && link == null), 'It’s the last line, and takes the room under it');

  final String title;

  /// Said, for somebody's own words: they can be long.
  final TypeStyle type;

  /// Never told by the colour alone.
  final String? state;
  final Glyph? glyph;
  final Tone tone;

  /// What the title means, in full sentences.
  final String? prose;
  final String? about;

  /// One of the facts in `about` that opens something.
  final FactLink? aboutLink;

  /// VoiceOver says the title when it changes.
  final bool isLive;

  /// How far it is, at the end of its state.
  final String? count;

  /// Goes to what the state is about.
  final VoidCallback? onState;

  /// What it's a part of, under the line about it.
  final Widget? link;

  /// Under the words: a goal's thread runs from edge to edge here.
  final Widget? under;

  /// All of it but what runs from edge to edge.
  Widget get words => Builder(builder: _words);

  @override
  Widget build(BuildContext context) =>
      Column(crossAxisAlignment: CrossAxisAlignment.stretch, children: [_words(context), ?under]);

  Widget _words(BuildContext context) {
    final palette = Palette.of(context), shades = palette.shades(tone), aboutLink = this.aboutLink;
    final sides = Sides.of(context), top = const EdgeInsets.only(top: Space.related);
    final lines = Padding(
      padding: sides + top + EdgeInsets.only(bottom: aboutLink == null ? Space.gutter : 0),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: Space.related,
        children: [
          if (state case final state?) _state(state, shades.onTint),
          Semantics(
            identifier: 'title',
            container: true,
            header: true,
            namesRoute: true,
            liveRegion: isLive,
            child: Words(
              title,
              type,
              color: palette.text,
              maxLines: type == TypeStyle.said && !Room.of(context).isLargeText ? 6 : null,
            ),
          ),
          if (prose case final prose?)
            Semantics(
              identifier: 'prose',
              container: true,
              child: Said(prose, TypeStyle.body, color: palette.prose),
            ),
          if (about case final about? when aboutLink == null)
            Semantics(
              identifier: 'about',
              container: true,
              child: Words(about, TypeStyle.meta, color: palette.faint),
            ),
          ?link,
        ],
      ),
    );
    if (aboutLink == null) return lines;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        lines,
        Padding(
          padding: sides,
          child: FactLine(about!, id: 'about', link: aboutLink, room: top + const EdgeInsets.only(bottom: Space.gutter)),
        ),
      ],
    );
  }

  Widget _state(String state, Color color) {
    final words = Words(state, TypeStyle.metaStrong, color: color);
    final count = switch (this.count) {
      final count? => Words(count, TypeStyle.metaStrong, color: color, isTabular: true),
      null => null,
    };
    final icon = glyph == null ? null : GlyphIcon(glyph!, size: 20, color: color);
    // With large text the count goes under the state.
    Widget line(Widget state) => SizedBox(
      width: double.infinity,
      child: Wrap(
        alignment: WrapAlignment.spaceBetween,
        crossAxisAlignment: WrapCrossAlignment.center,
        spacing: Space.related,
        children: [state, ?count],
      ),
    );
    if (onState == null) {
      return MergeSemantics(
        child: Semantics(
          identifier: 'state',
          container: true,
          child: line(Row(mainAxisSize: MainAxisSize.min, spacing: Space.related, children: [?icon, Flexible(child: words)])),
        ),
      );
    }
    return line(
      Press(
        id: 'state',
        onTap: onState,
        corner: Corner.tag,
        builder: (_, isPressed) => Opacity(
          opacity: isPressed ? .6 : 1,
          child: ConstrainedBox(
            constraints: const BoxConstraints(minHeight: Measure.hit),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              spacing: Space.related,
              children: [?icon, Flexible(child: words), GlyphIcon(Glyph.go, size: 16, color: color)],
            ),
          ),
        ),
      ),
    );
  }
}

/// A part of a page, under its own title.
class PageSection extends StatelessWidget {
  const PageSection({super.key, this.id, this.title, this.titleId, required this.child});

  /// For its Semantics identifier.
  final String? id;
  final String? title;
  final String? titleId;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final section = Padding(
      padding: Sides.of(context) + const EdgeInsets.only(top: Space.group),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          if (title case final title?)
            Padding(
              padding: const EdgeInsets.only(bottom: Space.related),
              child: Semantics(
                header: true,
                identifier: titleId,
                child: Words(title, TypeStyle.bold, color: Palette.of(context).text),
              ),
            ),
          child,
        ],
      ),
    );
    if (id == null) return section;
    return Semantics(identifier: id, container: true, explicitChildNodes: true, child: section);
  }
}
