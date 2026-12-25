import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../compose/picker.dart';
import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../parts/buttons.dart';
import '../../parts/press.dart';
import '../../parts/rows.dart';
import '../../parts/sheet.dart';
import '../../store/mac_face.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/metrics.dart';
import '../../theme/motion.dart';
import '../../theme/palette.dart';
import '../../theme/type_style.dart';
import '../work/two_columns.dart';
import 'alert_preview.dart';
import 'mac_pic.dart';

/// What the owner calls a Mac on this phone, and the picture they tell it by.
class FacePlace extends Place {
  const FacePlace(this.store);

  final MacStore store;

  @override
  String get mac => store.id;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => _FacePage(this, key: ValueKey(store));
}

class _FacePage extends StatefulWidget {
  const _FacePage(this.place, {super.key});

  final FacePlace place;

  @override
  State<_FacePage> createState() => _FacePageState();
}

class _FacePageState extends State<_FacePage> {
  static const _emoji = {
    '💼': 'Briefcase',
    '🏠': 'House',
    '🎮': 'Game controller',
    '🧪': 'Test tube',
    '🎧': 'Headphones',
    '📚': 'Books',
    '🚀': 'Rocket',
  };

  /// The photo that was just picked. It gets a file once it's saved.
  static const _newPhoto = PhotoPicture('');

  late final _mac = widget.place.store;
  late final _nickname = TextEditingController(text: _mac.record.nickname)..addListener(_redraw);
  late final Picker _picker;
  late MacPicture? _picture = _mac.picture;
  Uint8List? _taken;

  /// The owner's own, which stay beside the others when one of those is chosen.
  late PhotoPicture? _photo = switch (_picture) {
    final PhotoPicture photo => photo,
    _ => null,
  };
  late EmojiPicture? _other = switch (_picture) {
    final EmojiPicture other when !_emoji.containsKey(other.emoji) => other,
    _ => null,
  };

  String get _name => _nickname.text.trim();
  bool get _hasChanged => _name != (_mac.record.nickname ?? '') || _picture != _mac.picture;

  @override
  void initState() {
    super.initState();
    _picker = Frame.read(context).macs.world.picker;
  }

  @override
  void dispose() {
    _picker.closeEmoji();
    _nickname.dispose();
    super.dispose();
  }

  void _redraw() => setState(() {});

  void _choose(MacPicture? picture) {
    _picker.closeEmoji();
    Haptic.choose.play();
    setState(() => _picture = picture);
  }

  Future<void> _choosePhoto() async {
    _putAway();
    final photo = await _picker.square();
    if (photo == null || !mounted) return;
    _taken = photo;
    _choose(_photo = _newPhoto);
  }

  Future<void> _chooseEmoji() async {
    _putAway();
    final emoji = await _picker.emoji();
    if (emoji == null || !mounted) return;
    final picture = EmojiPicture(emoji);
    if (!_emoji.containsKey(emoji)) _other = picture;
    _choose(picture);
  }

  void _putAway() {
    FocusManager.instance.primaryFocus?.unfocus();
    _picker.closeEmoji();
  }

  void _save() {
    final name = _name, macs = Frame.read(context).macs;
    final picture = _picture == _newPhoto ? macs.keepPhoto(_taken!) : _picture;
    _mac.setFace(name.isEmpty ? null : name, picture);
    Haptic.sent.play();
    _close();
  }

  /// Back to the Mac's own sheet, which it was opened from.
  void _close() => Frame.read(context)
    ..close(widget.place)
    ..openMac(_mac);

  void _popped(bool didPop, Object? _) {
    final frame = Frame.read(context);
    // Closed any other way, it's off the stack by now.
    if (didPop && frame.openIn(frame.tab).any((page) => identical(page.place, widget.place))) frame.openMac(_mac);
  }

  Future<void> _leave() async {
    _putAway();
    if (!_hasChanged) return _close();
    final discards = await openSheet<bool>(context, (_) => const _DiscardSheet());
    if ((discards ?? false) && mounted) _close();
  }

  @override
  Widget build(BuildContext context) => PopScope(
    // What's changed isn't swiped away.
    canPop: !_hasChanged,
    onPopInvokedWithResult: _popped,
    child: PageFrame(
      id: 'face',
      title: 'Name and picture',
      isForm: true,
      keepsBar: true,
      leave: Leave.cancel,
      onLeave: _leave,
      trailing: Pill('Save', id: 'save', look: PillLook.main, isSmall: true, isInBar: true, onTap: _save),
      hasSearch: false,
      hasUndos: false,
      slivers: [
        SliverToBoxAdapter(
          child: TwoColumns(first: [_naming(context)], second: [_picturing(context)]),
        ),
        SliverToBoxAdapter(
          child: SizedBox(height: Space.group + Room.of(context).edges.bottom),
        ),
      ],
    ),
  );

  Widget _naming(BuildContext context) {
    final macs = Frame.of(context).macs, name = _name;
    final same = macs.all.where((other) => other != _mac && MacFace.isSame(other.name, name)).firstOrNull;
    return PageSection(
      id: 'name',
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          AlertPreview(
            name: MacFace.nameFor(
              nickname: name.isEmpty ? null : name,
              own: _mac.ownName,
              hasPicture: _picture != null,
              others: macs.namesBeside(_mac),
            ),
            picture: _picture,
            photo: _picture == _newPhoto ? _taken : null,
          ),
          const SizedBox(height: Space.gutter),
          _NameCard(_nickname, hint: _mac.ownName),
          Semantics(
            identifier: 'same-name',
            container: true,
            liveRegion: true,
            child: same == null
                ? const SizedBox.shrink()
                : Padding(
                    padding: const EdgeInsets.only(top: Space.item),
                    child: Words(
                      '${same.ownName} is already called ${same.name}.',
                      TypeStyle.meta,
                      color: Palette.of(context).faint,
                    ),
                  ),
          ),
        ],
      ),
    );
  }

  Widget _picturing(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      PageSection(
        id: 'pictures',
        title: 'Picture',
        child: LayoutBuilder(
          builder: (context, room) {
            final count = ((room.maxWidth + Space.item) / (64 + Space.item)).floor().clamp(1, 12);
            final width = (room.maxWidth - (count - 1) * Space.item) / count;
            return Wrap(
              spacing: Space.item,
              runSpacing: Space.item,
              children: [for (final tile in _tiles()) SizedBox(width: width, child: tile)],
            );
          },
        ),
      ),
      const SizedBox(height: Space.related),
      _GoRow('Choose a photo', id: 'choose-photo', glyph: Glyph.photos, onTap: _choosePhoto),
      _GoRow('Another emoji', id: 'another-emoji', glyph: Glyph.smile, onTap: _chooseEmoji),
    ],
  );

  Iterable<Widget> _tiles() sync* {
    Widget tile(String id, String label, MacPicture? picture) => _Tile(
      id: 'picture-$id',
      label: label,
      picture: picture,
      photo: picture == _newPhoto ? _taken : null,
      isChosen: _picture == picture,
      onTap: () => _choose(picture),
    );
    yield tile('none', 'No picture', null);
    if (_photo case final photo?) yield tile('photo', 'Your photo', photo);
    if (_other case final other?) yield tile('emoji', 'Your emoji', other);
    for (final MapEntry(key: emoji, value: label) in _emoji.entries) {
      yield tile(label.toLowerCase().replaceAll(' ', '-'), label, EmojiPicture(emoji));
    }
  }
}

/// Where the nickname is typed, with its label inside.
class _NameCard extends StatefulWidget {
  const _NameCard(this.words, {required this.hint});

  final TextEditingController words;
  final String hint;

  @override
  State<_NameCard> createState() => _NameCardState();
}

class _NameCardState extends State<_NameCard> {
  /// How long it is before the room that's left is told.
  static const _nearEnd = 15;

  final _focus = FocusNode();

  @override
  void dispose() {
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context), length = widget.words.text.characters.length;
    return GestureDetector(
      onTap: _focus.requestFocus,
      excludeFromSemantics: true,
      child: ListenableBuilder(
        listenable: _focus,
        builder: (_, child) => Container(
          padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.item),
          decoration: BoxDecoration(color: palette.raised, borderRadius: BorderRadius.circular(Corner.control)),
          foregroundDecoration: BoxDecoration(
            borderRadius: BorderRadius.circular(Corner.control),
            border: _focus.hasFocus
                ? Border.all(color: palette.primary, width: 2)
                : Border.all(color: palette.outline),
          ),
          child: child,
        ),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Row(
              spacing: Space.related,
              children: [
                Expanded(
                  child: ExcludeSemantics(child: Words('Nickname', TypeStyle.meta, color: palette.faint)),
                ),
                Semantics(
                  identifier: 'count',
                  container: true,
                  liveRegion: true,
                  child: length < _nearEnd
                      ? const SizedBox.shrink()
                      : Words('$length of ${MacFace.most}', TypeStyle.metaStrong, color: palette.faint, isTabular: true),
                ),
              ],
            ),
            Semantics(
              identifier: 'nickname',
              label: 'Nickname',
              container: true,
              child: TextField(
                controller: widget.words,
                focusNode: _focus,
                inputFormatters: [LengthLimitingTextInputFormatter(MacFace.most)],
                textInputAction: TextInputAction.done,
                textCapitalization: TextCapitalization.words,
                autocorrect: false,
                cursorColor: palette.primary,
                style: TypeStyle.strong.on(palette.text),
                decoration: InputDecoration.collapsed(
                  hintText: widget.hint,
                  hintStyle: TypeStyle.body.on(palette.faint),
                ).copyWith(constraints: const BoxConstraints(minHeight: 28)),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile({
    required this.id,
    required this.label,
    required this.picture,
    required this.photo,
    required this.isChosen,
    required this.onTap,
  });

  final String id;
  final String label;
  final MacPicture? picture;
  final Uint8List? photo;
  final bool isChosen;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: id,
      label: label,
      isChosen: isChosen,
      onTap: onTap,
      scale: .97,
      corner: Corner.control,
      builder: (_, _) => Stack(
        children: [
          Container(
            height: 68,
            alignment: Alignment.center,
            foregroundDecoration: BoxDecoration(
              borderRadius: BorderRadius.circular(Corner.control),
              border: isChosen ? Border.all(color: palette.primary, width: 2) : null,
            ),
            child: picture == null
                ? Container(
                    width: 60,
                    height: 60,
                    alignment: Alignment.center,
                    decoration: BoxDecoration(color: palette.sunken, borderRadius: BorderRadius.circular(15)),
                    child: Words('None', TypeStyle.metaStrong, color: palette.text, most: 22),
                  )
                : MacPic(picture, size: 60, photo: photo),
          ),
          if (isChosen)
            Positioned(
              top: 0,
              right: 0,
              child: Container(
                width: 22,
                height: 22,
                alignment: Alignment.center,
                decoration: BoxDecoration(color: palette.primary, shape: BoxShape.circle),
                child: const GlyphIcon(Glyph.tick, size: 16, color: Palette.onPrimary),
              ),
            ),
        ],
      ),
    );
  }
}

/// A line from edge to edge that opens something of iOS's.
class _GoRow extends StatelessWidget {
  const _GoRow(this.label, {required this.id, required this.glyph, required this.onTap});

  final String label;
  final String id;
  final Glyph glyph;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final palette = Palette.of(context);
    return Press(
      id: id,
      onTap: onTap,
      builder: (_, isPressed) => Container(
        color: isPressed ? palette.sunken : null,
        constraints: const BoxConstraints(minHeight: Measure.button),
        padding: Sides.of(context) + const EdgeInsets.symmetric(vertical: Space.related),
        child: Row(
          spacing: Space.item,
          children: [
            GlyphIcon(glyph, color: palette.faint),
            Expanded(child: Words(label, TypeStyle.body, color: palette.text)),
            GlyphIcon(Glyph.go, size: 16, color: palette.faint),
          ],
        ),
      ),
    );
  }
}

class _DiscardSheet extends StatelessWidget {
  const _DiscardSheet();

  @override
  Widget build(BuildContext context) => SheetFrame(
    'Discard changes?',
    id: 'discard',
    isQuestion: true,
    children: [
      Padding(
        padding: const EdgeInsets.symmetric(horizontal: Space.gutter, vertical: Space.related),
        child: ButtonRow([
          Pill('Keep editing', id: 'keep-editing', onTap: () => Navigator.of(context).pop(false)),
          Pill('Discard', id: 'discard-now', look: PillLook.danger, onTap: () => Navigator.of(context).pop(true)),
        ]),
      ),
    ],
  );
}
