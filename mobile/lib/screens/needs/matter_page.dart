import 'package:flutter/widgets.dart' hide Row;

import '../../api/mac_error.dart';
import '../../frame/frame.dart';
import '../../frame/page_frame.dart';
import '../../needs/doing.dart';
import '../../needs/matter.dart';
import '../../parts/buttons.dart';
import '../../parts/rows.dart';
import '../../store/mac_store.dart';
import 'matter_view.dart';

/// The page of one thing that needs the owner. It can be opened by its key alone, as from a push.
class MatterPlace extends Place {
  MatterPlace(this.mac, this.key);
  MatterPlace.of(Matter matter) : this(matter.mac.id, matter.key);

  @override
  FrameTab get tab => FrameTab.needs;

  @override
  final String mac;
  final String key;

  @override
  Widget page(BuildContext context) => _Finding(this, key: ValueKey('$mac $key'));
}

class _Finding extends StatefulWidget {
  const _Finding(this.place, {super.key});

  final MatterPlace place;

  @override
  State<_Finding> createState() => _FindingState();
}

class _FindingState extends State<_Finding> {
  late Frame _frame;
  MacStore? _mac;

  /// Kept once it's found: the page still says what became of it when the list no longer has it.
  Matter? _matter;
  var _isGone = false;
  var _isAsking = false;
  var _wasConnected = false;
  MacError? _error;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _frame = Frame.of(context);
    final mac = _frame.macs[widget.place.mac];
    if (identical(mac, _mac)) return;
    _mac?.removeListener(_heard);
    _mac = mac?..addListener(_heard);
    _wasConnected = mac?.isConnected ?? false;
    _find();
  }

  @override
  void dispose() {
    _mac?.removeListener(_heard);
    super.dispose();
  }

  /// A Mac that answers again is asked again.
  void _heard() {
    final isConnected = _mac?.isConnected ?? false;
    if (isConnected && !_wasConnected) _find();
    _wasConnected = isConnected;
  }

  Future<void> _again() async {
    _mac?.tryNow();
    await _find();
    // The list may have had it by now.
    if (mounted) setState(() {});
  }

  Future<void> _find() async {
    final mac = _mac, key = widget.place.key, desk = _frame.needsDesk;
    if (mac == null || _matter != null || _isAsking) return;
    if (desk.known(mac.id, key) case final known?) {
      _matter = known;
      return;
    }
    if (desk.heldItem(key, mac) case final held?) {
      _matter = desk.matter(mac, held);
      return;
    }
    _isAsking = true;
    try {
      final item = await desk.find(key, mac);
      if (item != null) _matter = desk.matter(mac, item);
      _isGone = item == null;
      _error = null;
    } on MacError catch (error) {
      _error = error;
    } finally {
      _isAsking = false;
    }
    if (mounted) setState(() {});
  }

  @override
  Widget build(BuildContext context) {
    final mac = _mac;
    if (_matter case final matter? when mac != null) return MatterView(matter);
    final isGone = _isGone || mac == null;
    return PageFrame(
      id: 'item',
      title: 'Needs me',
      leave: Leave.back,
      leaveLabel: FrameTab.needs.title,
      macs: [?mac],
      refresh: mac == null ? null : _again,
      actions: [
        if (isGone) Pill('Back to Needs me', id: 'back-to-needs', onTap: () => _frame.go(FrameTab.needs)),
      ],
      slivers: [
        SliverToBoxAdapter(
          child: isGone
              ? const QuietBlock('It doesn’t need you now')
              : switch (_error?.why(mac)) {
                  final why? => QuietBlock(why, id: 'trouble'),
                  null => const SkeletonRows(count: 3),
                },
        ),
      ],
    );
  }
}
