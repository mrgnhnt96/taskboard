import 'package:flutter/widgets.dart';

import '../../compose/composer.dart';
import '../../compose/listener.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/new_menu.dart';
import '../../frame/page_frame.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../ideas/idea_page.dart';
import '../plan/plan_page.dart';
import '../thing_page.dart';
import 'compose_field.dart';
import 'compose_options.dart';
import 'compose_sheets.dart';

/// Where something new is written.
class NewPlace extends Place {
  /// Not a constant: the frame closes the page by which one it is.
  // ignore: prefer_const_constructors_in_immutables
  NewPlace(this.thing, {this.bringing});

  final NewThing thing;

  /// Words that are written already, to begin with.
  final Bringing? bringing;

  @override
  FrameTab get tab => switch (thing) {
    NewThing.task || NewThing.goal => FrameTab.goals,
    NewThing.idea || NewThing.backlog => FrameTab.ideas,
  };

  @override
  Widget page(BuildContext context) => _ComposePage(this);
}

class _ComposePage extends StatefulWidget {
  const _ComposePage(this.place);

  final NewPlace place;

  @override
  State<_ComposePage> createState() => _ComposePageState();
}

class _ComposePageState extends State<_ComposePage> {
  late final Frame _frame = Frame.read(context);
  late final _composer = Composer(
    widget.place.thing,
    _frame,
    close: () => _frame.close(widget.place),
    open: _open,
  );
  final _focuses = {for (final field in Field.values) field: FocusNode(debugLabel: field.name)};

  /// The question that has its sheet open.
  Asking? _asked;

  @override
  void initState() {
    super.initState();
    _composer.addListener(_changed);
    // Once the page is there, so the keyboard doesn't come up under it. A goal starts with speaking.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (widget.place.bringing case final words?) _composer.bring(words);
      if (widget.place.thing != NewThing.goal && _composer.asking == null) _focuses[Field.words]!.requestFocus();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _composer.projects.follow(Frame.of(context).shown);
  }

  @override
  void dispose() {
    _composer
      ..removeListener(_changed)
      ..dispose();
    for (final focus in _focuses.values) {
      focus.dispose();
    }
    super.dispose();
  }

  void _changed() {
    setState(() {});
    if (_composer.asking case final asking? when !identical(asking, _asked)) _ask(asking).ignore();
  }

  Future<void> _ask(Asking asking) async {
    _asked = asking;
    _rest();
    await openSheet<void>(
      context,
      (_) => switch (asking) {
        AskKeep() => KeepSheet(_composer),
        AskClash(:final words) => ClashSheet(_composer, words),
        AskMatch(:final matches) => MatchSheet(_composer, matches),
      },
    );
    _asked = null;
    if (mounted && identical(_composer.asking, asking)) _composer.forgetAsking();
  }

  /// Where the owner is taken once it's sent.
  void _open(Sent sent) {
    final Home(:mac, :project) = sent.home;
    switch (sent) {
      case SentGoal(:final plan):
        final place = PlanPlace(mac.id, plan);
        // It was tried again from its own page, which is there still.
        if (!place.isSameAs(_frame.openIn(_frame.tab).lastOrNull?.place)) _frame.push(place);
      case SentIdea(:final ref):
        _frame.push(IdeaPlace(mac.id, ref));
      case SentTask(:final ref, :final title, :final isStarted):
        _frame.push(
          ThingPlace(
            mac,
            tab: FrameTab.goals,
            id: 'task',
            title: title,
            state: isStarted ? 'Started' : 'Saved',
            glyph: Glyph.task,
            tone: isStarted ? Tone.working : Tone.idle,
            ref: ref,
            project: project,
          ),
        );
      case SentIssue(:final ref, :final title):
        _frame.push(
          ThingPlace(
            mac,
            tab: FrameTab.ideas,
            id: 'issue',
            title: title,
            state: 'Backlog',
            glyph: Glyph.backlog,
            tone: Tone.idle,
            ref: ref,
            project: project,
          ),
        );
    }
  }

  void _rest() => FocusManager.instance.primaryFocus?.unfocus();

  void _listen() {
    _rest();
    Haptic.press.play();
    _composer.listen().ignore();
  }

  void _leave() {
    _rest();
    _composer.leave();
  }

  bool get _isOff => _composer.isSending || (_composer.home?.mac.isGone ?? true);

  /// A goal starts with speaking it.
  bool get _isSpoken => _composer.thing == NewThing.goal && _composer.writing.words.trim().isEmpty;

  @override
  Widget build(BuildContext context) {
    // Whether its Mac can be reached.
    Frame.of(context);
    final room = Room.of(context), thing = _composer.thing;
    // In a low screen the keyboard leaves room for the words alone.
    final isTight = room.isShort && MediaQuery.viewInsetsOf(context).bottom > 0;
    return PageFrame(
      id: 'new-${thing.name}',
      title: 'New ${thing.title.toLowerCase()}',
      isForm: true,
      leave: Leave.cancel,
      onLeave: _leave,
      lead: _kind(),
      trailing: isTight ? _main(isSmall: true) : null,
      hasSearch: false,
      hasUndos: false,
      notice: isTight ? null : _notice(),
      actions: isTight
          ? const []
          : [
              if (!_composer.isListening && !_isSpoken) ...[
                Pill.round(Glyph.mic, id: 'dictate', label: 'Dictate', onTap: _listen),
                if (thing == NewThing.task && _composer.canStart)
                  Pill('Save', id: 'save', onTap: _isOff ? null : () => _composer.send(How.save)),
              ],
              _main(),
            ],
      slivers: [
        SliverFillRemaining(
          hasScrollBody: false,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              Expanded(child: _writing(room)),
              if (!isTight) ComposeOptions(_composer, onProject: () => _sheet(ProjectsSheet(_composer))),
            ],
          ),
        ),
      ],
    );
  }

  void _sheet(Widget sheet) {
    _composer.stopListening();
    _rest();
    openSheet<void>(context, (_) => sheet).ignore();
  }

  Widget _kind() {
    final text = Palette.of(context).text, title = _composer.thing.title;
    return Press(
      id: 'kind',
      label: 'New ${title.toLowerCase()}',
      hint: 'Changes what this is',
      onTap: () => _sheet(KindsSheet(_composer)),
      corner: Corner.tag,
      builder: (_, _) => Container(
        constraints: const BoxConstraints(minHeight: Measure.hit),
        padding: const EdgeInsets.symmetric(horizontal: Space.related),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          spacing: Space.inside,
          children: [
            Flexible(child: Words(title, TypeStyle.strong, color: text, maxLines: 1, most: 28)),
            GlyphIcon(Glyph.down, size: 16, color: text),
          ],
        ),
      ),
    );
  }

  Widget _writing(Room room) {
    final palette = Palette.of(context), isGoal = _composer.thing == NewThing.goal;
    final isBeside = room.isShort && !room.isLargeText;
    ComposeField field(Field field, String label) =>
        ComposeField(_composer, field, label: label, focus: _focuses[field]!, next: _focuses[Field.detail]!);
    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      excludeFromSemantics: true,
      onTap: () => _focuses[isGoal ? Field.words : _composer.field]!.requestFocus(),
      child: ColoredBox(
        color: palette.raised,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Expanded(
              child: Padding(
                padding: Sides.of(context) + EdgeInsets.only(top: isBeside ? 0 : Space.related, bottom: Space.gutter),
                child: isGoal
                    ? field(Field.words, 'What should be true when it’s done?')
                    : Flex(
                        direction: isBeside ? Axis.horizontal : Axis.vertical,
                        crossAxisAlignment: isBeside ? CrossAxisAlignment.start : CrossAxisAlignment.stretch,
                        spacing: isBeside ? Space.section : Space.group,
                        children: [
                          for (final one in [field(Field.words, 'Title'), field(Field.detail, 'Details')])
                            isBeside ? Expanded(child: one) : one,
                        ],
                      ),
              ),
            ),
            ?_trouble(),
            if (_composer.isListening)
              VoiceBars(_composer.levels)
            else if (isGoal)
              ListenableBuilder(
                listenable: _focuses[Field.words]!,
                builder: (_, _) => FieldRule(isOn: _focuses[Field.words]!.hasFocus),
              ),
          ],
        ),
      ),
    );
  }

  /// What's wrong with what was asked of the form itself.
  Widget? _trouble() {
    final isDenied = !_composer.isMissing && _composer.listenTrouble == ListenTrouble.denied;
    final words = switch (_composer.listenTrouble) {
      _ when _composer.isMissing =>
        _composer.thing == NewThing.goal ? 'Say or write what you want first.' : 'Give it a title first.',
      ListenTrouble.denied => 'The microphone is off for Taskboard.',
      ListenTrouble.unavailable => 'Dictation isn’t available right now.',
      null => null,
    };
    if (words == null) return null;
    return Padding(
      padding: Sides.of(context) + const EdgeInsets.only(bottom: Space.related),
      child: Notice(
        words,
        id: 'trouble',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (isDenied) LinkWords('Open Settings', id: 'open-settings', onTap: () => Phone.open(Phone.settings)),
        ],
      ),
    );
  }

  Widget? _notice() {
    if (_composer.home case Home(:final mac)) {
      if (Reading.of(mac).whyNothingCanBeSent case final why?) return Notice(why, id: 'cannot-send', tone: Tone.failed);
    }
    if (_composer.failure case final failure?) {
      return Notice(
        failure.words,
        id: 'not-sent',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [LinkWords(failure.again, id: 'again', onTap: () => _composer.send(failure.how))],
      );
    }
    return null;
  }

  Pill _main({bool isSmall = false}) {
    if (_composer.isListening) {
      return Pill(
        'Done',
        id: 'dictate-done',
        look: PillLook.main,
        glyph: Glyph.tick,
        isSmall: isSmall,
        onTap: _composer.stopListening,
      );
    }
    if (_isSpoken) {
      return Pill(
        isSmall ? 'Speak' : 'Speak your goal',
        id: 'speak',
        look: PillLook.main,
        glyph: Glyph.mic,
        isSmall: isSmall,
        onTap: _listen,
      );
    }
    return Pill(
      _composer.isSending ? 'Sending…' : _composer.sendLabel,
      id: 'send',
      look: PillLook.main,
      glyph: _composer.needsFace && !isSmall ? Glyph.face : null,
      isSmall: isSmall,
      onTap: _isOff ? null : _composer.send,
    );
  }
}
