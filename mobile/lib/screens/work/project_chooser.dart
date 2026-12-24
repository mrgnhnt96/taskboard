import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../compose/drafts.dart';
import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../frame/together.dart';
import '../../models/mac.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../parts/word_field.dart';
import '../../store/contents.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';

/// Every project on the shown Macs, in the place of the page that asked for one.
class ProjectChooser extends StatefulWidget {
  const ProjectChooser(
    this.projects, {
    super.key,
    required this.chosen,
    required this.onPick,
    required this.onBack,
    required this.backTo,
    this.whyNot,
    this.hasAll = false,
    this.keepsKeyboard = false,
  });

  /// So few are seen at a glance. More of them have a field to find one.
  static const few = 8;

  static bool comesFirst(Project one, Project other) => one.name.compareTo(other.name) < 0;

  final Together<Project> projects;
  final Spot? chosen;

  /// Null for all of them.
  final ValueSetter<Home?> onPick;
  final VoidCallback onBack;

  /// As in `Back to Goals`.
  final String backTo;

  /// Why a project can't be chosen.
  final String? Function(Home)? whyNot;
  final bool hasAll;

  /// The keyboard was up when this opened, so it stays.
  final bool keepsKeyboard;

  @override
  State<ProjectChooser> createState() => _ProjectChooserState();
}

class _ProjectChooserState extends State<ProjectChooser> {
  static const _recents = 3;
  static const _quiet = Duration(milliseconds: 500);

  final _words = TextEditingController();
  final _focus = FocusNode();
  final _scroll = ScrollController();
  Timer? _saying;
  var _last = '';

  @override
  void initState() {
    super.initState();
    _words.addListener(_find);
    if (widget.keepsKeyboard) _focus.requestFocus();
  }

  @override
  void dispose() {
    _saying?.cancel();
    _words.dispose();
    _focus.dispose();
    _scroll.dispose();
    super.dispose();
  }

  String get _asked => _words.text.trim().toLowerCase().replaceAll(RegExp(r'\s+'), '-');

  void _find() {
    if (_words.text == _last) return;
    setState(() => _last = _words.text);
    if (_scroll.hasClients) _scroll.jumpTo(0);
    _saying?.cancel();
    if (_asked.isEmpty) return;
    // How many there are, once the typing stops.
    _saying = Timer(_quiet, () {
      final count = _matches.length;
      _say(count == 0 ? _none : '$count ${count == 1 ? 'project' : 'projects'}');
    });
  }

  void _say(String words) {
    if (mounted) SemanticsService.sendAnnouncement(View.of(context), words, Directionality.of(context)).ignore();
  }

  String get _none => 'No project matches “${_words.text.trim()}”';

  List<Home> get _all =>
      [for (final Placed(:mac, :item) in widget.projects.rows) Home(mac, item.name, canRun: item.canRun)];

  /// Those that start with what's asked for come first.
  List<Home> get _matches {
    final all = _all, asked = _asked;
    int placeIn(Home home) => home.project.toLowerCase().indexOf(asked);
    return [
      ...all.where((one) => placeIn(one) == 0),
      ...all.where((one) => placeIn(one) > 0),
    ];
  }

  String? _whyNot(Home home) => widget.whyNot?.call(home);

  void _pick(Home? home) {
    Haptic.choose.play();
    widget.onPick(home);
  }

  /// Return takes the first that can be chosen.
  void _done() {
    if (_asked.isEmpty) return _focus.requestFocus();
    final matches = _matches, top = matches.where((one) => _whyNot(one) == null).firstOrNull;
    if (top != null) return _pick(top);
    _focus.requestFocus();
    Haptic.refused.play();
    if (matches.firstOrNull case final first?) _say('${first.project}: ${_whyNot(first)}');
  }

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: widget.projects,
    builder: (context, _) {
      Frame.of(context);
      final projects = widget.projects;
      if (projects.hasMore) projects.more().ignore();
      return CallbackShortcuts(
        bindings: {
          const SingleActivator(LogicalKeyboardKey.escape): widget.onBack,
          const SingleActivator(LogicalKeyboardKey.arrowDown): () =>
              FocusManager.instance.primaryFocus?.focusInDirection(TraversalDirection.down),
        },
        child: PageFrame(
          id: 'projects',
          title: 'Project',
          isForm: true,
          isRaised: true,
          leave: Leave.back,
          leaveLabel: 'Back to ${widget.backTo}',
          onLeave: widget.onBack,
          line: projects.rows.length > ProjectChooser.few ? _field() : null,
          lineIsTitle: true,
          hasSearch: false,
          hasUndos: false,
          scroll: _scroll,
          slivers: _slivers(context),
        ),
      );
    },
  );

  Widget _field() => WordField(
    id: 'find-project',
    label: 'Find a project',
    hint: 'Find a project',
    words: _words,
    focus: _focus,
    glyph: Glyph.search,
    action: TextInputAction.done,
    isPlain: true,
    keepsKeyboard: true,
    onDone: (_) => _done(),
    trailing: _words.text.isEmpty
        ? null
        : GlyphButton(
            Glyph.no,
            id: 'find-clear',
            label: 'Clear',
            size: 20,
            onTap: () {
              _words.clear();
              _focus.requestFocus();
            },
          ),
  );

  List<Widget> _slivers(BuildContext context) {
    final projects = widget.projects, all = _all, asked = _asked;
    if (all.isEmpty) {
      return [
        SliverToBoxAdapter(
          child: projects.isLoading
              ? const SkeletonRows(count: 4)
              : projects.isUnknown
              ? const QuietBlock('Nothing read yet')
              : const QuietBlock('No projects yet', id: 'no-projects'),
        ),
      ];
    }
    if (asked.isNotEmpty) {
      final matches = _matches, top = matches.where((one) => _whyNot(one) == null).firstOrNull;
      if (matches.isEmpty) return [SliverToBoxAdapter(child: QuietBlock(_none, id: 'no-match'))];
      return [
        const SliverToBoxAdapter(child: SizedBox(height: Space.related)),
        _rows([for (final one in matches) _row(one, asked: asked, isTop: one == top)]),
      ];
    }
    final every = [if (widget.hasAll) _row(null)];
    if (all.length <= ProjectChooser.few) {
      return [
        const SliverToBoxAdapter(child: SizedBox(height: Space.related)),
        _rows([...every, for (final one in all) _row(one)]),
      ];
    }
    final recent = [
      for (final spot in Frame.of(context).drafts.used) ?all.where((one) => one.spot == spot).firstOrNull,
    ].take(_recents).toList();
    return [
      if (widget.hasAll) const SliverToBoxAdapter(child: SizedBox(height: Space.related)),
      if (widget.hasAll) _rows(every),
      if (recent.isNotEmpty) ...[
        const SliverToBoxAdapter(child: GroupHeading('Recent', above: Space.item)),
        _rows([for (final one in recent) _row(one)]),
      ],
      if (recent.isNotEmpty) const SliverToBoxAdapter(child: GroupHeading('Other projects')),
      _rows([
        for (final one in all)
          if (!recent.contains(one)) _row(one),
      ]),
    ];
  }

  Widget _rows(List<_ProjectRow> rows) => SliverList.builder(itemCount: rows.length, itemBuilder: (_, place) => rows[place]);

  _ProjectRow _row(Home? home, {String asked = '', bool isTop = false}) {
    final whyNot = home == null ? null : _whyNot(home);
    return _ProjectRow(
      home,
      about: whyNot ?? (home == null ? null : Frame.read(context).nameOf(home.mac)),
      isChosen: home?.spot == widget.chosen,
      isTop: isTop,
      asked: asked,
      onTap: whyNot == null ? () => _pick(home) : null,
    );
  }
}

class _ProjectRow extends StatelessWidget {
  const _ProjectRow(
    this.home, {
    required this.about,
    required this.isChosen,
    required this.isTop,
    required this.asked,
    required this.onTap,
  });

  final Home? home;
  final String? about;
  final bool isChosen;

  /// Return chooses it.
  final bool isTop;

  /// The part of its name that's marked.
  final String asked;
  final VoidCallback? onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), name = home?.project ?? 'All projects';
    final from = asked.isEmpty ? 0 : name.toLowerCase().indexOf(asked), to = from + asked.length;
    return Press(
      id: home == null ? 'project-all' : 'project-$name',
      onTap: onTap,
      isChosen: isChosen,
      builder: (context, isPressed) => Container(
        color: isPressed || isTop ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(Glyph.folder, color: palette.faint),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Words.rich(
                    TextSpan(
                      children: [
                        TextSpan(text: name.substring(0, from)),
                        TextSpan(
                          text: name.substring(from, to),
                          style: const TextStyle(decoration: TextDecoration.underline, decorationThickness: 2),
                        ),
                        TextSpan(text: name.substring(to)),
                      ],
                    ),
                    TypeStyle.strong,
                    color: onTap == null ? palette.faint : palette.text,
                  ),
                  if (about case final about?) Words(about, TypeStyle.meta, color: palette.faint),
                ],
              ),
            ),
            if (isChosen) GlyphIcon(Glyph.tick, color: palette.link),
          ],
        ),
      ),
    );
  }
}

/// The chooser as a page of its own, over a list that's kept to one project.
class ProjectsPlace extends Place {
  /// Not a constant: the frame closes the page by which one it is.
  // ignore: prefer_const_constructors_in_immutables
  ProjectsPlace(this.tab, {required this.chosen, required this.onPick});

  @override
  final FrameTab tab;
  final Spot? chosen;
  final ValueSetter<Spot?> onPick;

  @override
  Widget page(BuildContext context) => Following<Project>(
    make: (mac) => mac.projects(),
    comesFirst: ProjectChooser.comesFirst,
    builder: (context, projects) {
      final frame = Frame.read(context);
      return ProjectChooser(
        projects,
        chosen: chosen,
        hasAll: true,
        backTo: tab == FrameTab.goals ? tab.title : 'Backlog',
        onBack: () => frame.close(this),
        onPick: (home) {
          onPick(home?.spot);
          frame.close(this);
        },
      );
    },
  );
}
