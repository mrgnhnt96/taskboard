import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../models/mac.dart';
import '../models/releases.dart';
import '../parts/press.dart';
import '../parts/rows.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';
import '../theme/palette.dart';
import '../theme/type_style.dart';
import 'thing_page.dart';

/// A release that's on its way, or didn't come out. A project has one at a time.
class Cut {
  const Cut(this.mac, this.project, this.name, this.state);

  final MacStore mac;
  final String project;
  final String name;
  final CutState state;

  static Cut? of(MacStore mac, Releases all) {
    final project = all.project ?? '';
    if (all.pending case final pending?) {
      final isNow = pending.running == true || pending.now == true;
      return Cut(mac, project, pending.name, isNow ? CutState.building : CutState.waiting);
    }
    if (all.dropped case final dropped?) return Cut(mac, project, dropped.name, CutState.failed);
    return switch (all.releases?.firstOrNull) {
      MadeRelease(failedAt: _?, :final name) => Cut(mac, project, name, CutState.failed),
      MadeRelease(shipped: true) => null,
      MadeRelease(:final shipped, :final runLooking, :final name) when shipped == false || runLooking == true => Cut(
        mac,
        project,
        name,
        CutState.building,
      ),
      _ => null,
    };
  }
}

enum CutState {
  failed('Failed', Glyph.stop, Tone.failed),
  building('Building', Glyph.releases, Tone.working),
  waiting('Waiting', Glyph.clock, Tone.idle);

  const CutState(this.words, this.glyph, this.tone);

  final String words;
  final Glyph glyph;
  final Tone tone;
}

/// The releases of every project that has them, on the Macs that are shown.
class Cuts extends ChangeNotifier {
  final _projects = <MacStore, Listing<Project>>{};
  final _releases = <(MacStore, String), Detail<Releases>>{};

  void follow(List<MacStore> macs) {
    for (final mac in [..._projects.keys]) {
      if (!macs.contains(mac)) _projects.remove(mac)!.dispose();
    }
    for (final mac in macs) {
      _projects[mac] ??= mac.projects()..addListener(_changed);
    }
    _match();
  }

  void _changed() {
    _match();
    notifyListeners();
  }

  void _match() {
    final wanted = {
      for (final MapEntry(key: mac, value: projects) in _projects.entries)
        for (final project in projects.rows)
          if (project.releases) (mac, project.name),
    };
    for (final one in [..._releases.keys]) {
      if (!wanted.contains(one)) _releases.remove(one)!.dispose();
    }
    for (final one in wanted) {
      _releases[one] ??= one.$1.releases(one.$2)..addListener(notifyListeners);
    }
  }

  List<Cut> get now => [
    for (final MapEntry(key: (mac, _), :value) in _releases.entries)
      if (value.value case final all?) ?Cut.of(mac, all),
  ]..sort((one, other) => one.state.index.compareTo(other.state.index));

  Future<void> refresh() => Future.wait([
    for (final projects in _projects.values) projects.refresh(),
    for (final releases in _releases.values) releases.refresh(),
  ]);

  @override
  void dispose() {
    for (final one in [..._projects.values, ..._releases.values]) {
      one.dispose();
    }
    super.dispose();
  }
}

/// Keeps [Cuts] to the Macs that are shown.
class FollowingCuts extends StatefulWidget {
  const FollowingCuts({super.key, required this.builder});

  final Widget Function(BuildContext context, Cuts cuts) builder;

  @override
  State<FollowingCuts> createState() => _FollowingCutsState();
}

class _FollowingCutsState extends State<FollowingCuts> {
  final _cuts = Cuts();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _cuts.follow(Frame.of(context).shown);
  }

  @override
  void dispose() {
    _cuts.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      ListenableBuilder(listenable: _cuts, builder: (context, _) => widget.builder(context, _cuts));
}

/// The way to Releases, at the end of the line of filters on Goals. Quiet until a release fails or is building.
class ReleasesLink extends StatelessWidget {
  const ReleasesLink({super.key});

  @override
  Widget build(BuildContext context) => FollowingCuts(
    builder: (context, cuts) {
      final palette = Palette.of(context), now = cuts.now;
      int count(CutState state) => now.where((cut) => cut.state == state).length;
      final (state, many) = switch ((count(CutState.failed), count(CutState.building))) {
        (0, 0) => (null, 0),
        (0, final building) => (CutState.building, building),
        (final failed, _) => (CutState.failed, failed),
      };
      final color = palette.shades(state?.tone ?? Tone.idle).color;
      return Press(
        id: 'releases',
        onTap: () => Frame.read(context).push(const ReleasesPlace()),
        scale: .97,
        corner: Measure.hit / 2,
        builder: (_, _) => Container(
          constraints: const BoxConstraints(minHeight: Measure.hit),
          padding: const EdgeInsets.symmetric(horizontal: Space.item),
          decoration: BoxDecoration(
            color: palette.raised.withValues(alpha: .72),
            borderRadius: BorderRadius.circular(Measure.hit / 2),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            spacing: Space.related,
            children: [
              GlyphIcon((state ?? CutState.building).glyph, size: 20, color: state == null ? palette.text : color),
              Flexible(
                child: Words.rich(
                  TextSpan(
                    text: 'Releases',
                    children: [
                      if (state != null) ...[
                        const TextSpan(text: ' · '),
                        TextSpan(
                          text: '$many ${state.words.toLowerCase()}',
                          style: TextStyle(color: color),
                        ),
                      ],
                    ],
                  ),
                  TypeStyle.metaStrong,
                  color: palette.text,
                  maxLines: 1,
                  most: 22,
                ),
              ),
              GlyphIcon(Glyph.go, size: 16, color: palette.text),
            ],
          ),
        ),
      );
    },
  );
}

/// The releases, under Goals. The tabs stay.
class ReleasesPlace extends Place {
  const ReleasesPlace();

  @override
  FrameTab get tab => FrameTab.goals;
  @override
  bool get keepsTabs => true;

  @override
  Widget page(BuildContext context) => FollowingCuts(
    builder: (context, cuts) {
      final frame = Frame.of(context), now = cuts.now;
      return PageFrame(
        id: 'releases',
        title: 'Releases',
        isMain: true,
        hasTabs: true,
        leave: Leave.back,
        leaveLabel: 'Back to Goals',
        trailing: const MacsButton(),
        macs: frame.shown,
        refresh: cuts.refresh,
        slivers: [
          if (now.isNotEmpty) ...[
            SliverToBoxAdapter(child: GroupHeading('In progress', count: now.length)),
            SliverList.builder(itemCount: now.length, itemBuilder: (_, place) => _line(frame, now[place])),
          ],
        ],
      );
    },
  );

  static Widget _line(Frame frame, Cut cut) => ItemRow(
    id: 'release-${cut.name}',
    glyph: cut.state.glyph,
    tone: cut.state.tone,
    title: cut.name,
    about: About(cut.state.words, tone: cut.state.tone),
    where: [cut.project, ?frame.nameOf(cut.mac)].join(' · '),
    onTap: () => frame.push(
      ThingPlace(
        cut.mac,
        tab: FrameTab.goals,
        id: 'release',
        title: cut.name,
        state: cut.state.words,
        glyph: cut.state.glyph,
        tone: cut.state.tone,
        project: cut.project,
      ),
    ),
  );
}
