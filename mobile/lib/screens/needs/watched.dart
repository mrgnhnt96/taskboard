import 'package:flutter/widgets.dart';

import '../../store/detail.dart';
import '../../store/mac_store.dart';

/// Reads one thing of a Mac while it's on the screen. `builder` gets null until it came, and when there's none to read.
class Watched<T extends Object> extends StatefulWidget {
  const Watched(this.mac, this.ref, {super.key, required this.read, required this.builder});

  final MacStore mac;
  final String? ref;
  final Detail<T> Function(MacStore mac, String ref) read;
  final Widget Function(BuildContext context, T? value) builder;

  @override
  State<Watched<T>> createState() => _WatchedState();
}

class _WatchedState<T extends Object> extends State<Watched<T>> {
  Detail<T>? _detail;

  @override
  void initState() {
    super.initState();
    _read();
  }

  @override
  void didUpdateWidget(Watched<T> old) {
    super.didUpdateWidget(old);
    if (identical(old.mac, widget.mac) && old.ref == widget.ref) return;
    _detail?.dispose();
    _read();
  }

  void _read() => _detail = switch (widget.ref) {
    final ref? => widget.read(widget.mac, ref),
    null => null,
  };

  @override
  void dispose() {
    _detail?.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => switch (_detail) {
    final detail? => ListenableBuilder(
      listenable: detail,
      builder: (context, _) => widget.builder(context, detail.value),
    ),
    null => widget.builder(context, null),
  };
}
