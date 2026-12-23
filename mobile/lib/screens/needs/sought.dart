import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';

/// Where VoiceOver goes when the row it was on leaves the list. `sought` has the id of the row to go to.
class Sought extends StatefulWidget {
  const Sought(this.id, {super.key, required this.sought, required this.child});

  final String id;
  final ValueNotifier<String?> sought;
  final Widget child;

  @override
  State<Sought> createState() => _SoughtState();
}

class _SoughtState extends State<Sought> {
  @override
  void initState() {
    super.initState();
    widget.sought.addListener(_look);
    _look();
  }

  @override
  void didUpdateWidget(Sought old) {
    super.didUpdateWidget(old);
    if (old.id != widget.id) _look();
  }

  @override
  void dispose() {
    widget.sought.removeListener(_look);
    super.dispose();
  }

  void _look() {
    if (widget.sought.value != widget.id) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (!mounted || widget.sought.value != widget.id) return;
      widget.sought.value = null;
      context.findRenderObject()?.sendSemanticsEvent(const FocusSemanticEvent());
    });
  }

  @override
  Widget build(BuildContext context) => Semantics(container: true, explicitChildNodes: true, child: widget.child);
}
