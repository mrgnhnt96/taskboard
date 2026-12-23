import 'package:flutter/services.dart';
import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/macs_sheet.dart';
import '../frame/page_frame.dart';
import '../parts/buttons.dart';
import '../parts/word_field.dart';
import '../store/mac_store.dart';
import '../theme/glyph.dart';
import '../theme/metrics.dart';

/// A search over the page it was opened from.
class SearchPlace extends Place {
  SearchPlace({MacStore? only}) : _only = only?.id;

  /// The Mac it starts on.
  final String? _only;

  @override
  FrameTab get tab => FrameTab.goals;

  @override
  Widget page(BuildContext context) => SearchPage(only: _only);
}

class SearchPage extends StatefulWidget {
  const SearchPage({super.key, this.only});

  final String? only;

  @override
  State<SearchPage> createState() => _SearchPageState();
}

class _SearchPageState extends State<SearchPage> {
  final _words = TextEditingController();
  final _focus = FocusNode();

  /// The Mac this search is on. The page underneath keeps its own.
  late var _only = widget.only;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) _focus.requestFocus();
    });
  }

  @override
  void dispose() {
    _words.dispose();
    _focus.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final frame = Frame.of(context), room = Room.of(context);
    final only = switch (_only) {
      final id? => frame.macs[id],
      null => null,
    };
    final isMany = frame.macs.all.length > 1;
    final macs = MacsButton(only: only, choose: (mac) => setState(() => _only = mac?.id));
    final isBeside = room.isShort && !room.isLargeText;
    return PageFrame(
      id: 'search',
      title: 'Search',
      isMain: true,
      leave: Leave.back,
      hasSearch: false,
      macs: [?only, if (only == null) ...frame.macs.all],
      offersTailscale: false,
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
      head: isMany && !isBeside
          ? Builder(
              builder: (context) => Padding(
                padding: EdgeInsets.fromLTRB(room.left, Space.inside, room.right, Space.related),
                child: Align(alignment: Alignment.centerLeft, child: macs),
              ),
            )
          : null,
      slivers: const [],
    );
  }
}
