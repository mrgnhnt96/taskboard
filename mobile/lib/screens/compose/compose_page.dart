import 'package:flutter/semantics.dart';
import 'package:material_ui/material_ui.dart';

import '../../compose/attached.dart';
import '../../compose/composer.dart';
import '../../compose/drafts.dart';
import '../../compose/listener.dart';
import '../../compose/picker.dart';
import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/new_menu.dart';
import '../../frame/page_frame.dart';
import '../../native/phone.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/press.dart';
import '../../parts/sheet.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../ideas/idea_page.dart';
import '../plan/plan_page.dart';
import '../work/issue_page.dart';
import '../work/project_chooser.dart';
import '../work/task_page.dart';
import 'attachments.dart';
import 'compose_field.dart';
import 'compose_options.dart';
import 'compose_sheets.dart';
import 'project_line.dart';

/// Where something new is written.
class NewPlace extends Place {
  /// Not a constant: the frame closes the page by which one it is.
  // ignore: prefer_const_constructors_in_immutables
  NewPlace(this.draft, {this.bringing}) : editing = null;

  /// A planned task, which is changed as it was written.
  NewPlace.edit(Editing this.editing) : draft = Draft.loose(NewThing.task, editing.was), bringing = null;

  final Draft draft;

  /// Words that are written already, to begin with.
  final Bringing? bringing;
  final Editing? editing;

  @override
  FrameTab get tab => switch (draft.thing) {
    NewThing.task || NewThing.prompt => FrameTab.goals,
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
    widget.place.draft,
    _frame,
    editing: widget.place.editing,
    close: () => _frame.close(widget.place),
    open: _open,
  );
  final _focuses = {for (final field in Field.values) field: FocusNode(debugLabel: field.name)};

  final _attachments = GlobalKey();

  /// Something may have been copied in another app.
  late final AppLifecycleListener _life;

  /// The chooser is in the place of the form. The form stays under it, so its words keep their cursor.
  var _isChoosing = false;

  /// The field that had the keyboard before.
  Field? _wrote;

  /// The question that has its sheet open.
  Asking? _asked;

  @override
  void initState() {
    super.initState();
    _composer.addListener(_changed);
    _life = AppLifecycleListener(onResume: () => _composer.lookAtCopied().ignore());
    _composer.lookAtCopied().ignore();
    // Once the page is there, so the keyboard doesn't come up under it. A prompt starts with speaking.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted) return;
      if (widget.place.bringing case final words?) _composer.bring(words);
      if (widget.place.draft.thing != NewThing.prompt && _composer.asking == null) _focuses[Field.words]!.requestFocus();
    });
  }

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _composer.projects.follow(Frame.of(context).shown);
  }

  @override
  void dispose() {
    _life.dispose();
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
        AskKeepChanges() => KeepChangesSheet(_composer),
        AskClash(:final words, :final draft) => ClashSheet(_composer, words, draft),
        AskMatch(:final matches) => MatchSheet(_composer, matches),
      },
    );
    _asked = null;
    if (mounted && identical(_composer.asking, asking)) _composer.forgetAsking();
  }

  /// Where the owner is taken once it's sent.
  void _open(Sent sent) {
    final mac = sent.home.mac;
    switch (sent) {
      case SentPrompt(:final plan):
        final place = PlanPlace(mac.id, plan);
        // It was tried again from its own page, which is there still.
        if (!place.isSameAs(_frame.openIn(_frame.tab).lastOrNull?.place)) _frame.push(place);
      case SentIdea(:final ref):
        _frame.push(IdeaPlace(mac.id, ref));
      case SentTask(:final ref):
        _frame.push(TaskPlace(mac.id, ref));
      case SentIssue(:final ref):
        _frame.push(IssuePlace(mac.id, ref));
    }
  }

  void _rest() => FocusManager.instance.primaryFocus?.unfocus();

  void _listen() {
    _rest();
    Haptic.press.play();
    _composer.listen().ignore();
  }

  void _pick() {
    Haptic.press.play();
    _composer.stopListening();
    _wrote = _writes;
    // Few projects have no field to keep the keyboard for.
    if (_composer.projects.rows.length <= ProjectChooser.few) _rest();
    setState(() => _isChoosing = true);
  }

  void _picked([Home? home]) {
    if (home != null) _composer.choose(home);
    setState(() => _isChoosing = false);
    _writeOn();
  }

  /// The field that has the keyboard.
  Field? get _writes => _focuses.entries.where((one) => one.value.hasFocus).firstOrNull?.key;

  /// Goes on where the owner was writing.
  void _writeOn() {
    if (_wrote case final field?) {
      _focuses[field]!.requestFocus();
    } else {
      _rest();
    }
  }

  Future<void> _attach() async {
    _composer.stopListening();
    if (!_composer.checkRoom()) return;
    _wrote = _writes;
    await _composer.lookAtCopied();
    if (!mounted) return;
    _rest();
    final from = await openSheet<PickFrom>(context, (_) => AttachSheet(_composer));
    if (!mounted) return;
    from == null ? _writeOn() : await _pickFrom(from);
  }

  Future<void> _pickAnother(PickFrom from) {
    _wrote = _writes;
    return _pickFrom(from);
  }

  Future<void> _pickFrom(PickFrom from) async {
    final before = _composer.writing.attached.length;
    await _composer.attach(from);
    if (!mounted) return;
    _writeOn();
    final came = _composer.writing.attached.skip(before);
    if (came.isNotEmpty) {
      final words = '${Attached.count(came)} attached';
      SemanticsService.sendAnnouncement(View.of(context), words, Directionality.of(context)).ignore();
    }
    // Under the words they'd be out of sight in a full page.
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final shown = _attachments.currentContext;
      if (shown == null || !shown.mounted || _wrote != null) return;
      Scrollable.ensureVisible(shown, alignmentPolicy: ScrollPositionAlignmentPolicy.keepVisibleAtEnd).ignore();
    });
  }

  void _send([How how = How.main]) {
    if (_composer.writing.attached.isNotEmpty) _rest();
    _composer.send(how).ignore();
  }

  void _leave() {
    _rest();
    _composer.leave();
  }

  bool get _isOff => _composer.isSending || _composer.isAttaching || _composer.isOff;

  /// A prompt starts with speaking it.
  bool get _isSpoken => _composer.thing == NewThing.prompt && _composer.writing.isEmpty;

  @override
  Widget build(BuildContext context) => PopScope(
    // Back from the chooser goes to the words, and changes to a task aren't swiped away.
    canPop: !_isChoosing && !_composer.isHeld,
    child: Stack(
      fit: StackFit.expand,
      children: [
        Offstage(offstage: _isChoosing, child: _form(context)),
        if (_isChoosing)
          ProjectChooser(
            _composer.projects,
            chosen: _composer.home?.spot,
            whyNot: _composer.whyNot,
            backTo: 'the ${_composer.thing.title.toLowerCase()}',
            keepsKeyboard: _wrote != null,
            onBack: _picked,
            onPick: _picked,
          ),
      ],
    ),
  );

  Widget _form(BuildContext context) {
    // Whether its Mac can be reached.
    Frame.of(context);
    final room = Room.of(context), thing = _composer.thing, isEditing = _composer.editing != null;
    // In a low screen the keyboard leaves room for the words alone.
    final hasKeyboard = MediaQuery.viewInsetsOf(context).bottom > 0;
    final isTight = (room.isShort || room.isFull) && hasKeyboard;
    // So does a high one when the letters are large, but for the buttons.
    final isCrowded = room.isLargeText && hasKeyboard;
    return PageFrame(
      id: isEditing ? 'edit-task' : 'new-${thing.name}',
      title: isEditing ? 'Edit task' : 'New ${thing.title.toLowerCase()}',
      isForm: true,
      leave: Leave.cancel,
      onLeave: _leave,
      lead: isEditing ? null : _held(_kind()),
      line: _held(ProjectLine(_composer, onTap: _pick)),
      trailing: isTight ? _main(isSmall: true) : null,
      hasSearch: false,
      hasUndos: false,
      notice: isTight ? null : _notice(),
      instead: _composer.isUploading ? _sending() : null,
      actions: isTight || _composer.isUploading
          ? const []
          : [
              if (!_composer.isListening && !isCrowded && _composer.canAttach) _clip(),
              if (!_composer.isListening && !_isSpoken && !isCrowded) ...[
                Pill.round(Glyph.mic, id: 'dictate', label: 'Dictate', onTap: _listen),
                if (_composer.canSave)
                  Pill('Save', id: 'save', isInBar: true, onTap: _isOff ? null : () => _send(How.save)),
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
              if (!isTight && !isCrowded) _held(ComposeOptions(_composer)),
            ],
          ),
        ),
      ],
    );
  }

  /// Nothing of it changes while its pictures and files are going.
  Widget _held(Widget child) => IgnorePointer(
    ignoring: _composer.isUploading,
    child: Opacity(opacity: _composer.isUploading ? .5 : 1, child: child),
  );

  Pill _clip() {
    final all = _composer.writing.attached;
    return Pill.round(
      Glyph.clip,
      id: 'attach',
      label: all.isEmpty ? 'Attach' : 'Attach, ${Attached.count(all)} attached',
      count: all.length,
      onTap: _composer.isSending || _composer.isAttaching ? null : () => _attach().ignore(),
    );
  }

  /// Which one is going, and Stop.
  Widget _sending() {
    final all = _composer.writing.attached, place = _composer.sendingAt ?? 0;
    return Row(
      spacing: Space.item,
      children: [
        Expanded(
          child: Semantics(
            identifier: 'sending',
            container: true,
            liveRegion: true,
            child: Words(
              all.length == 1 ? 'Sending ${Attached.count(all)}' : 'Sending ${place + 1} of ${all.length}',
              TypeStyle.strong,
              color: Palette.of(context).working.color,
            ),
          ),
        ),
        Pill('Stop', id: 'stop-sending', isInBar: true, onTap: _composer.stopSending),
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
            Flexible(child: Words(title, TypeStyle.strong, color: text, maxLines: 1, most: 22)),
            GlyphIcon(Glyph.down, size: 16, color: text),
          ],
        ),
      ),
    );
  }

  Widget _writing(Room room) {
    final palette = Palette.of(context), isPrompt = _composer.thing == NewThing.prompt;
    final isBeside = room.isShort;
    ComposeField field(Field field, String label) =>
        ComposeField(
          _composer,
          field,
          label: label,
          focus: _focuses[field]!,
          next: _focuses[Field.detail]!,
          onPaste: () => _pickAnother(PickFrom.paste).ignore(),
        );
    final line = isBeside
        ? VerticalDivider(width: 1, thickness: 1, color: palette.divider)
        : Divider(height: 1, thickness: 1, color: palette.divider);
    final fields = isPrompt
        ? [Expanded(child: field(Field.words, 'What do you want done?'))]
        : [
            if (isBeside) Expanded(child: field(Field.words, 'Title')) else field(Field.words, 'Title'),
            line,
            Expanded(child: field(Field.detail, 'Details')),
          ];
    return Padding(
      padding: EdgeInsets.fromLTRB(
        room.left,
        room.isShort ? Space.related : Space.inside,
        room.right,
        room.isShort ? Space.related : Space.gutter,
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Expanded(
            child: DecoratedBox(
              decoration: BoxDecoration(
                color: palette.raised,
                borderRadius: BorderRadius.circular(Corner.control),
                border: Border.all(color: palette.outline, strokeAlign: BorderSide.strokeAlignOutside),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Expanded(
                    child: _held(
                      Flex(
                        direction: isBeside ? Axis.horizontal : Axis.vertical,
                        crossAxisAlignment: CrossAxisAlignment.stretch,
                        children: fields,
                      ),
                    ),
                  ),
                  if (_composer.writing.attached.isNotEmpty || _composer.attachNote != null)
                    Attachments(_composer, key: _attachments, onPick: (from) => _pickAnother(from).ignore()),
                ],
              ),
            ),
          ),
          ?_trouble(),
          if (_composer.isListening)
            Padding(
              padding: const EdgeInsets.only(top: Space.item),
              child: VoiceBars(_composer.levels),
            ),
        ],
      ),
    );
  }

  /// What's wrong with what was asked of the form itself.
  Widget? _trouble() {
    final isDenied = _composer.listenTrouble == ListenTrouble.denied;
    final words = switch (_composer.listenTrouble) {
      ListenTrouble.denied => 'The microphone is off for Taskboard.',
      ListenTrouble.unavailable => 'Dictation isn’t available right now.',
      null => null,
    };
    if (words == null) return null;
    return Padding(
      padding: const EdgeInsets.only(top: Space.item),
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
    // The project's own line says it when it's only about that one.
    if (_composer.home case final home? when _composer.whyNot(home) == null) {
      if (Reading.of(home.mac).whyNothingCanBeSent case final why?) return Notice(why, id: 'cannot-send', tone: Tone.failed);
    }
    if (_composer.failure case final failure?) {
      return Notice(
        failure.words,
        id: 'not-sent',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [LinkWords(failure.again, id: 'again', onTap: () => _send(failure.how))],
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
        isInBar: true,
        onTap: _composer.stopListening,
      );
    }
    if (_isSpoken) {
      return Pill(
        isSmall ? 'Speak' : 'Speak your prompt',
        id: 'speak',
        look: PillLook.main,
        glyph: Glyph.mic,
        isSmall: isSmall,
        isInBar: true,
        onTap: _listen,
      );
    }
    return Pill(
      _composer.isSending ? 'Sending…' : _composer.sendLabel,
      id: 'send',
      look: PillLook.main,
      glyph: _composer.needsFace && !isSmall ? Glyph.face : null,
      isSmall: isSmall,
      isInBar: true,
      onTap: _isOff ? null : _send,
    );
  }
}
