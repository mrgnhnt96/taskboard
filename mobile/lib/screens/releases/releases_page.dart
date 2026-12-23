import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/macs_sheet.dart';
import '../../frame/page_frame.dart';
import '../../models/releases.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../releases/cut.dart';
import '../../releases/cuts.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import 'cut_page.dart';
import 'release_rows.dart';
import 'work_list.dart';

/// The releases, under Goals. The tabs stay.
class ReleasesPlace extends Place {
  const ReleasesPlace();

  @override
  FrameTab get tab => FrameTab.goals;
  @override
  bool get keepsTabs => true;

  @override
  Widget page(BuildContext context) => FollowingCuts(builder: (context, cuts) => _ReleasesPage(cuts));
}

/// Which project's next release is shown, as it's remembered.
const _chosen = 'releases-project';

class _ReleasesPage extends StatefulWidget {
  const _ReleasesPage(this.cuts);

  final Cuts cuts;

  @override
  State<_ReleasesPage> createState() => _ReleasesPageState();
}

class _ReleasesPageState extends State<_ReleasesPage> {
  Cuts get _cuts => widget.cuts;

  void _choose(Frame frame, List<Shop> shops, Shop? shop) => openSheet<void>(
    context,
    (context) => SheetFrame(
      'Next release of',
      id: 'release-of',
      children: [
        for (final one in shops)
          Choice(
            one.project,
            id: 'release-of-${one.mac.id}-${one.project}',
            glyph: Glyph.releases,
            about: [?_standing(one.releases), ?frame.nameOf(one.mac)].join(' · '),
            isChosen: one.id == shop?.id,
            onTap: () {
              Haptic.choose.play();
              Navigator.pop(context);
              setState(() => frame.settings[_chosen] = one.id);
            },
          ),
      ],
    ),
  ).ignore();

  static String? _standing(Releases? releases) {
    if (releases == null) return null;
    return switch (releases.current) {
      Cut(state: CutState.waiting, :final name, :final after) =>
        '$name waiting for ${after.length == 1 && after.single.ref.startsWith('T') ? 'a task' : 'a goal'}',
      Cut(:final name, :final state) => '$name ${state.words.toLowerCase()}',
      null when (releases.unreleased ?? 0) == 0 => 'Everything is out',
      null => '${changesWords(releases.unreleased!)} to release',
    };
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), now = _cuts.now, shops = _cuts.shops;
    final saved = frame.settings[_chosen];
    final shop = shops.where((one) => one.id == saved).firstOrNull ?? shops.firstOrNull;
    final releases = shop?.releases;
    final block = shop == null || releases == null ? null : _Next(shop, releases, onChoose: shops.length < 2 ? null : () => _choose(frame, shops, shop));
    // The colour runs up into the bar, unless there's something in progress between them.
    final leads = block != null && now.isEmpty;
    final older = shop == null ? null : _cuts.olderOf(shop);
    final earlier = releases == null ? const <Cut>[] : [...releases.earlier, ...older!.under(releases)];
    return PageFrame(
      id: 'releases',
      title: 'Releases',
      isMain: true,
      hasTabs: true,
      tone: leads && !block.isEmpty ? Tone.release : Tone.plain,
      leave: Leave.back,
      leaveLabel: 'Back to Goals',
      trailing: const MacsButton(),
      macs: frame.shown,
      refresh: _cuts.refresh,
      head: leads ? block : null,
      slivers: [
        if (now.isNotEmpty) ...[
          const SliverToBoxAdapter(child: GroupHeading('In progress')),
          SliverList.builder(
            itemCount: now.length,
            itemBuilder: (_, place) => ReleaseRow(
              key: ValueKey('${now[place].mac.id} ${now[place].cut.project} ${now[place].cut.name}'),
              now[place],
              saysProject: true,
            ),
          ),
        ],
        if (block != null && !leads)
          SliverToBoxAdapter(
            child: Container(
              margin: const EdgeInsets.only(top: Space.item),
              color: block.isEmpty ? null : Palette.of(context).shades(Tone.release).tint,
              child: block,
            ),
          ),
        if (shop == null)
          SliverToBoxAdapter(child: _nothing())
        else if (releases == null)
          SliverToBoxAdapter(
            child: shop.page.isUnreadable
                ? _Unreadable(onAgain: () => shop.page.refresh().ignore())
                : const SkeletonRows(count: 4),
          )
        else ...[
          if ((releases.unreleased ?? 0) > 0)
            SliverToBoxAdapter(
              child: PageSection(
                id: 'unreleased',
                title: 'Not released yet',
                child: WorkList(key: ValueKey(shop.id), _cuts.contentsOf(shop)),
              ),
            ),
          if (earlier.isNotEmpty) ...[
            const SliverToBoxAdapter(child: GroupHeading('Earlier')),
            SliverList.builder(
              itemCount: earlier.length,
              itemBuilder: (_, place) => ReleaseRow(
                key: ValueKey(earlier[place].ref),
                (mac: shop.mac, cut: earlier[place]),
              ),
            ),
          ],
          if (older!.hasMore(releases))
            SliverToBoxAdapter(
              child: InSides(
                child: Align(
                  alignment: Alignment.centerLeft,
                  child: LinkWords(
                    older.isLoading ? 'Reading…' : 'Show older',
                    id: 'show-older',
                    isFlush: true,
                    onTap: older.isLoading || shop.mac.isGone ? null : () => older.show(shop.mac, releases).ignore(),
                  ),
                ),
              ),
            ),
          const SliverToBoxAdapter(child: SizedBox(height: Space.gutter)),
        ],
      ],
    );
  }

  Widget _nothing() {
    if (_cuts.isLoading) return const SkeletonRows(count: 4);
    if (_cuts.isUnknown) return const QuietBlock('Nothing read yet');
    return const QuietBlock(
      'No releases yet',
      text: 'Turn releases on for a project on your Mac, and they’re cut from here.',
    );
  }
}

class _Unreadable extends StatelessWidget {
  const _Unreadable({required this.onAgain});

  final VoidCallback onAgain;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.start,
    children: [
      const QuietBlock('Its releases can’t be read.', id: 'trouble'),
      InSides(
        child: LinkWords('Try again', id: 'read-again', isFlush: true, onTap: onAgain),
      ),
    ],
  );
}

/// The next release of one project: how much is in it, and the button that cuts it.
class _Next extends StatelessWidget {
  const _Next(this.shop, this.releases, {required this.onChoose});

  final Shop shop;
  final Releases releases;

  /// Null when it's the only project that has releases.
  final VoidCallback? onChoose;

  int get _count => releases.unreleased ?? 0;

  /// There's nothing to cut.
  bool get isEmpty => _count == 0 && releases.current == null;

  String get _says {
    final last = releases.last?.name;
    return switch (releases.current) {
      final now? when _count > 0 => '${changesWords(_count)} in ${now.name}',
      final now? => '${now.name} has no changes yet',
      null when _count > 0 => last == null ? '${changesWords(_count)} to release' : '${changesWords(_count)} since $last',
      null => last == null ? 'Nothing to release yet' : 'Everything finished is out in $last',
    };
  }

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), project = shop.project;
    final canCut = _count > 0 && releases.current == null;
    return Semantics(
      identifier: 'mac-${shop.mac.id}',
      container: true,
      explicitChildNodes: true,
      child: Padding(
        padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.gutter),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (onChoose case final onChoose?)
              Press(
                id: 'release-project',
                label: 'Project: $project',
                hint: 'Chooses another project',
                corner: Corner.tag,
                onTap: onChoose,
                builder: (_, isPressed) => Opacity(
                  opacity: isPressed ? .6 : 1,
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(minHeight: Measure.hit),
                    child: Row(
                      mainAxisSize: MainAxisSize.min,
                      spacing: Space.inside,
                      children: [
                        Flexible(child: Words(project, TypeStyle.bold, color: palette.text)),
                        GlyphIcon(Glyph.down, size: 16, color: palette.text),
                      ],
                    ),
                  ),
                ),
              )
            else
              Container(
                constraints: const BoxConstraints(minHeight: Measure.hit),
                alignment: Alignment.centerLeft,
                child: Semantics(
                  identifier: 'release-project',
                  child: Words(project, TypeStyle.bold, color: palette.text),
                ),
              ),
            Semantics(
              identifier: 'next-release',
              container: true,
              liveRegion: true,
              child: Words(_says, TypeStyle.title, color: palette.text),
            ),
            if (canCut)
              Padding(
                padding: const EdgeInsets.only(top: Space.gutter),
                child: SizedBox(
                  width: double.infinity,
                  child: Pill(
                    'Cut a release',
                    id: 'cut',
                    look: PillLook.main,
                    onTap: Reading.of(shop.mac).whyNothingCanBeSent != null
                        ? null
                        : () => Frame.read(context).push(CutPlace(shop.mac.id, project: project)),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}
