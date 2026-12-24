import 'package:flutter/widgets.dart';

import '../../frame/frame.dart';
import '../../frame/lost.dart';
import '../../frame/page_frame.dart';
import '../../models/work.dart';
import '../../needs/doing.dart';
import '../../parts/buttons.dart';
import '../../parts/notice.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import '../../theme/glyph.dart';
import '../../theme/palette.dart';
import '../../work/work_desk.dart';

/// Said by VoiceOver of what needs Face ID.
const asksForFace = 'Asks for Face ID';

/// Keeps the desk of a page about one thing on one Mac, and shows the page whenever the desk has news.
abstract class DeskedState<W extends StatefulWidget, D extends WorkDesk> extends State<W> {
  late Frame frame;
  D? _desk;

  /// The Mac's id.
  String get mac;

  /// As in `goal`, for `page-goal`.
  String get id;
  String get title;

  D make(MacStore mac);
  Widget page(BuildContext context, D desk);

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    frame = Frame.of(context);
    final mac = frame.macs[this.mac];
    if (mac != null && !identical(mac, _desk?.mac)) {
      _desk?.dispose();
      _desk = make(mac);
    }
  }

  @override
  void dispose() {
    _desk?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => switch (_desk) {
    final desk? => ListenableBuilder(listenable: desk, builder: (context, _) => page(context, desk)),
    null => PageFrame(
      id: id,
      title: title,
      leave: Leave.back,
      slivers: const [SliverToBoxAdapter(child: QuietBlock('Its Mac was removed'))],
    ),
  };

  /// Why nothing can be done now, or what couldn't be. `stop` is a stop that was sent and hasn't happened, and
  /// `onStop` sends it again.
  Widget? noticeOf(D desk, {required bool canAct, Unstopped? stop, (Doing, Future<void> Function())? onStop}) {
    if (canAct || desk.deed.failure != null || stop != null) {
      if (Reading.of(desk.mac).whyNothingCanBeSent case final why?) {
        return Notice(why, id: 'cannot-send', tone: Tone.idle);
      }
    }
    return switch (desk.deed.failure) {
      final failure? => Notice(
        failure.words,
        id: 'failure',
        tone: Tone.failed,
        glyph: Glyph.stop,
        actions: [
          if (failure.canTryAgain)
            LinkWords(failure.act.again, id: 'again', onTap: desk.isBusy ? null : () => desk.again().ignore()),
        ],
      ),
      null => switch (stop) {
        Unstopped(asking: true, :final words) => Notice(words, id: 'stop-asking', tone: Tone.idle, glyph: Glyph.mac),
        Unstopped(:final words) => Notice(
          words,
          id: 'not-stopped',
          tone: Tone.failed,
          glyph: Glyph.stop,
          actions: [
            if (onStop case (final doing, final send))
              LinkWords(doing.again, id: 'stop-again', onTap: desk.isBusy ? null : () => send().ignore()),
          ],
        ),
        null => null,
      },
    };
  }

  /// Instead of the contents: they're being read, or can't be.
  Widget waitingFor(D desk, {required String unreadable}) => SliverToBoxAdapter(
    child: switch (desk) {
      // Nothing is read until the Mac is back, and the banner says why.
      _ when desk.mac.isGone => const QuietBlock('Nothing read yet', id: 'unread'),
      _ when desk.isUnreadable => Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          QuietBlock(unreadable, id: 'trouble'),
          InSides(
            child: LinkWords('Try again', id: 'read-again', onTap: () => desk.refresh().ignore()),
          ),
        ],
      ),
      _ => const SkeletonRows(count: 3),
    },
  );
}
