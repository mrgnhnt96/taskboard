import 'dart:async';

import 'package:flutter/semantics.dart';
import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../models/work.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../parts/word_field.dart';
import '../../store/contents.dart';
import '../../store/detail.dart';
import '../../theme/glyph.dart';
import '../../theme/palette.dart';
import '../../work/goal_find.dart';
import '../../work/goal_tasks.dart';
import 'task_page.dart';
import 'work_rows.dart';

/// Finds a task of a goal by its name.
class GoalFindPlace extends Place {
  GoalFindPlace(this.mac, this.ref, this.name);

  @override
  final String mac;
  @override
  final String ref;

  /// The goal's.
  final String name;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _GoalFindPage(this, key: ValueKey('$mac $ref'));
}

class _GoalFindPage extends StatefulWidget {
  const _GoalFindPage(this.place, {super.key});

  final GoalFindPlace place;

  @override
  State<_GoalFindPage> createState() => _GoalFindPageState();
}

class _GoalFindPageState extends State<_GoalFindPage> {
  static const _quiet = Duration(milliseconds: 500);

  final _words = TextEditingController();
  final _focus = FocusNode();
  GoalFind? _find;
  Detail<Goal>? _goal;
  Timer? _saying;
  String? _said;

  @override
  void initState() {
    super.initState();
    _words.addListener(() => _find?.find(_words.text));
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _focus.requestFocus();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final mac = Frame.of(context).macs[widget.place.mac];
    if (mac == null || identical(mac, _find?.mac)) return;
    _find?.dispose();
    _goal?.dispose();
    _find = GoalFind(mac, widget.place.ref)..addListener(_sayLater);
    _goal = mac.goal(widget.place.ref);
  }

  @override
  void dispose() {
    _saying?.cancel();
    _find?.dispose();
    _goal?.dispose();
    _words.dispose();
    _focus.dispose();
    super.dispose();
  }

  String? get _heading => _find!.list.rows.isEmpty && _find!.words.isNotEmpty
      ? 'No task matches “${_find!.words}”'
      : _find!.heading(_goal!.value?.total ?? 0);

  /// How many there are, once the typing stops.
  void _sayLater() {
    _saying?.cancel();
    _saying = Timer(_quiet, () {
      final heading = _heading;
      if (!mounted || heading == null || _words.text.trim().isEmpty || heading == _said) return;
      _said = heading;
      SemanticsService.sendAnnouncement(View.of(context), heading, Directionality.of(context)).ignore();
    });
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), find = _find, goal = _goal;
    if (find == null || goal == null) {
      return const PageFrame(
        id: 'goal-find',
        title: 'Find a task',
        leave: Leave.back,
        slivers: [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
      );
    }
    final label = 'Find a task in ${widget.place.name}';
    return ListenableBuilder(
      listenable: Listenable.merge([find, goal]),
      builder: (context, _) => PageFrame(
        id: 'goal-find',
        title: label,
        isMain: true,
        hasSearch: false,
        macs: [find.mac],
        offersTailscale: false,
        lead: ListenableBuilder(
          listenable: _words,
          builder: (_, _) => WordField(
            id: 'find-words',
            label: label,
            hint: 'Find a task',
            words: _words,
            focus: _focus,
            glyph: Glyph.search,
            action: TextInputAction.search,
            isPlain: true,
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
          ),
        ),
        trailing: LinkWords('Cancel', id: 'find-cancel', isInBar: true, color: Palette.of(context).text, onTap: frame.pop),
        refresh: () => Future.wait([find.refresh(), goal.refresh()]),
        more: find.list.hasMore ? find.list.more : null,
        slivers: _slivers(context, find, goal.value),
      ),
    );
  }

  List<Widget> _slivers(BuildContext context, GoalFind find, Goal? goal) {
    final list = find.list, rows = list.rows;
    if (list.isUnreadable && rows.isEmpty) {
      return const [SliverToBoxAdapter(child: QuietBlock('Its tasks can’t be read'))];
    }
    if (!list.isLoaded && rows.isEmpty) return const [SliverToBoxAdapter(child: SkeletonRows())];
    if (rows.isEmpty) {
      return [
        SliverToBoxAdapter(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              QuietBlock(_heading ?? '', id: 'goal-find-none'),
              InSides(
                child: Pill(
                  'Search everything',
                  id: 'search-everything',
                  isSmall: true,
                  onTap: () => Frame.read(context).search(words: find.words),
                ),
              ),
            ],
          ),
        ),
      ];
    }
    final waves = {
      if (goal != null && goal.waves.length > 1)
        for (final wave in goal.waves) wave.wave: GoalTasks.titleOf(wave),
    };
    return [
      if (_heading case final heading?) SliverToBoxAdapter(child: GroupHeading(heading)),
      SliverList.builder(
        itemCount: rows.length,
        itemBuilder: (context, place) {
          final task = rows[place];
          return TaskLine(
            task,
            find.mac,
            key: ValueKey(task.ref),
            where: waves[task.wave],
            onTap: () => Frame.read(context).push(TaskPlace(find.mac.id, task.ref)),
          );
        },
      ),
      if (list.hasMore) const SliverToBoxAdapter(child: SkeletonRows(count: 2)),
    ];
  }
}
