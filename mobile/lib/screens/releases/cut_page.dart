import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/releases.dart';
import '../../models/work.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../parts/word_field.dart';
import '../../releases/cut.dart';
import '../../releases/cut_form.dart';
import '../../releases/release_contents.dart';
import '../../store/contents.dart';
import '../../store/detail.dart';
import '../../store/listing.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../needs/bits.dart';
import '../work/desked.dart';
import '../work/two_columns.dart';
import 'release_page.dart';
import 'work_list.dart';

/// The form for a project's next release, or for one that failed and is cut again.
class CutPlace extends Place {
  const CutPlace(this.mac, {required this.project, this.again});

  @override
  final String mac;
  final String project;

  /// What the one that failed was called, and said.
  final ({String name, String? notes})? again;

  CutKey get key => (mac: mac, project: project, again: again?.name);

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _CutPage(this, key: ValueKey(key));
}

class _CutPage extends StatefulWidget {
  const _CutPage(this.place, {super.key});

  final CutPlace place;

  @override
  State<_CutPage> createState() => _CutPageState();
}

class _CutPageState extends State<_CutPage> {
  late Frame _frame;
  late CutForm _form;
  MacStore? _mac;
  late Detail<Releases> _releases;
  late Listing<GoalRow> _goals;
  late ReleaseContents _contents;
  final _name = TextEditingController(), _notes = TextEditingController();
  final _nameFocus = FocusNode(debugLabel: 'cut-name'), _notesFocus = FocusNode(debugLabel: 'cut-notes');

  CutPlace get _place => widget.place;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _frame = Frame.of(context);
    final mac = _frame.macs[_place.mac];
    if (_mac != null || mac == null) return;
    _mac = mac;
    _form = _frame.cutForms.at(_place.key, notes: _place.again?.notes)..addListener(_changed);
    _releases = mac.releases(_place.project)..addListener(_read);
    _goals = mac.goals(GoalState.running, project: _place.project)..addListener(_read);
    _contents = ReleaseContents(mac, of: 'unreleased', project: _place.project)..addListener(_changed);
    _name.addListener(() => _form.name = _name.text);
    _notes.addListener(() => _form.notes = _notes.text);
    _read();
    _write();
  }

  @override
  void dispose() {
    if (_mac != null) {
      _form.removeListener(_changed);
      _releases.dispose();
      _goals.dispose();
      _contents.dispose();
    }
    _name.dispose();
    _notes.dispose();
    _nameFocus.dispose();
    _notesFocus.dispose();
    super.dispose();
  }

  void _read() {
    if (_releases.value case final releases?) {
      // It was cut after all, though the answer to it was lost.
      if (_form.take(releases) case final name?) {
        WidgetsBinding.instance.addPostFrameCallback((_) => _wasCut(name));
        return;
      }
    }
    if (_goals.isLoaded && !_goals.hasMore) _form.keep({for (final goal in _goals.rows) goal.ref});
    if (mounted) setState(() {});
  }

  void _changed() {
    _write();
    if (mounted) setState(() {});
  }

  void _write() {
    if (_name.text != _form.name) _name.text = _form.name;
    if (_notes.text != _form.notes) _notes.text = _form.notes;
  }

  void _wasCut(String name) {
    _frame.cutForms.drop(_place.key);
    // The owner may have left the form meanwhile.
    final isOpen = _frame.openIn(_frame.tab).any((open) => identical(open.place, _place));
    _frame.close(_place);
    // Back goes to the list: the page of the one that failed is about the same release.
    if (_place.again != null) {
      final failed = [for (final open in _frame.openIn(_frame.tab)) ?_failed(open.place)];
      failed.forEach(_frame.close);
    }
    if (isOpen) _frame.push(ReleasePlace(_place.mac, project: _place.project, name: name));
  }

  Place? _failed(Place place) => switch (place) {
    ReleasePlace(:final mac, :final project) when mac == _place.mac && project == _place.project => place,
    _ => null,
  };

  Future<void> _cut() async {
    FocusManager.instance.primaryFocus?.unfocus();
    Haptic.press.play();
    await _form.cut(_mac!, _releases.value, then: _wasCut);
    if (mounted && _form.nameTrouble != null) _nameFocus.requestFocus();
  }

  @override
  Widget build(BuildContext context) {
    final mac = _mac;
    if (mac == null) {
      return const PageFrame(
        id: 'cut',
        title: 'Cut a release',
        isForm: true,
        leave: Leave.cancel,
        hasSearch: false,
        hasUndos: false,
        slivers: [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
      );
    }
    // On its side the title is in the bar. In what the keyboard leaves of that there's room for the words alone.
    final isLow = Room.of(context).isShort, isTight = isLow && MediaQuery.viewInsetsOf(context).bottom > 0;
    final about = [_place.project, ?_frame.nameOf(mac)].join(' · ');
    return ListenableBuilder(
      listenable: mac,
      builder: (context, _) => PageFrame(
        id: 'cut',
        title: 'Cut a release',
        isForm: isLow,
        leave: Leave.cancel,
        hasSearch: false,
        hasUndos: false,
        head: isLow ? null : PageHead(title: 'Cut a release', about: about),
        trailing: isTight ? _main(mac, isSmall: true) : null,
        notice: isTight ? null : _notice(mac),
        actions: isTight ? const [] : [_main(mac)],
        slivers: [
          if (isLow)
            SliverToBoxAdapter(
              child: InSides(
                more: const EdgeInsets.only(top: Space.related),
                child: Words(about, TypeStyle.meta, color: Palette.of(context).prose),
              ),
            ),
          SliverToBoxAdapter(
            child: TwoColumns(first: [_words()], second: [?_when(), ?_work()]),
          ),
          const SliverToBoxAdapter(child: SizedBox(height: Space.group)),
        ],
      ),
    );
  }

  Widget _words() => InSides(
    more: const EdgeInsets.only(top: Space.gutter),
    child: Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      spacing: Space.gutter,
      children: [
        WordField(
          id: 'cut-name',
          label: 'Name',
          words: _name,
          focus: _nameFocus,
          isPlain: true,
          showsLabel: true,
          error: _form.nameTrouble,
          action: TextInputAction.next,
          onDone: (_) => _notesFocus.requestFocus(),
        ),
        WordField(
          id: 'cut-notes',
          label: 'Notes (optional)',
          words: _notes,
          focus: _notesFocus,
          lines: 6,
          showsLabel: true,
          action: TextInputAction.newline,
        ),
      ],
    ),
  );

  /// Only asked when there's something it could wait for.
  Widget? _when() {
    if (_goals.rows.isEmpty) return null;
    final isOff = _form.isSending;
    return PageSection(
      id: 'when',
      title: 'When',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: Space.related,
        children: [
          AnswerRow('Now', id: 'when-now', isChosen: !_form.waits, onTap: isOff ? null : () => _wait(false)),
          AnswerRow(
            'When goals finish',
            id: 'when-goals',
            isChosen: _form.waits,
            onTap: isOff ? null : () => _wait(true),
          ),
          if (_form.waits)
            Padding(
              padding: const EdgeInsets.only(left: 36),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                spacing: Space.related,
                children: [
                  for (final goal in _goals.rows)
                    AnswerRow(
                      goal.name,
                      key: ValueKey(goal.ref),
                      id: 'after-${goal.ref}',
                      about: '${goal.done} of ${goal.total} tasks',
                      isOneOfMany: true,
                      isChosen: _form.goals.contains(goal.ref),
                      onTap: isOff
                          ? null
                          : () {
                              Haptic.choose.play();
                              _form.choose(goal.ref);
                            },
                    ),
                  if (_goals.hasMore)
                    Align(
                      alignment: Alignment.centerLeft,
                      child: LinkWords(
                        'Show more',
                        id: 'more-goals',
                        isFlush: true,
                        onTap: _goals.isLoadingMore ? null : () => _goals.more().ignore(),
                      ),
                    ),
                ],
              ),
            ),
        ],
      ),
    );
  }

  void _wait(bool waits) {
    Haptic.choose.play();
    _form.waits = waits;
  }

  Widget? _work() {
    final list = _contents.list;
    if (list.isLoaded && list.total == 0) return null;
    return PageSection(
      id: 'work',
      title: list.isLoaded ? changesWords(list.total) : 'Changes',
      child: WorkList(_contents),
    );
  }

  Widget? _notice(MacStore mac) {
    if (Reading.of(mac).whyNothingCanBeSent case final why?) {
      return Notice(why, id: 'cannot-send', tone: Tone.idle);
    }
    if (_form.trouble == CutTrouble.noGoal) {
      return const Notice('Choose a goal to wait for.', id: 'no-goal', tone: Tone.failed, glyph: Glyph.stop);
    }
    return switch (_form.deed.failure) {
      final failure? => Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (failure.canTryAgain)
            LinkWords(failure.act.again, id: 'again', onTap: _form.isSending ? null : () => _cut().ignore()),
        ],
      ),
      null => null,
    };
  }

  Pill _main(MacStore mac, {bool isSmall = false}) => Pill(
    _form.isSending ? 'Sending…' : _form.verb,
    id: 'cut-now',
    look: PillLook.main,
    glyph: isSmall ? null : Glyph.face,
    hint: asksForFace,
    isSmall: isSmall,
    onTap: _form.isSending || mac.isGone ? null : () => _cut().ignore(),
  );
}
