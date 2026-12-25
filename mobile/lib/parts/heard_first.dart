import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';

/// Sends VoiceOver to [child] when it comes up, while [isOn].
class HeardFirst extends StatefulWidget {
  const HeardFirst({super.key, this.isOn = true, required this.child});

  final bool isOn;
  final Widget child;

  @override
  State<HeardFirst> createState() => _HeardFirstState();
}

class _HeardFirstState extends State<HeardFirst> {
  @override
  void initState() {
    super.initState();
    if (!widget.isOn) return;
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) context.findRenderObject()?.sendSemanticsEvent(const FocusSemanticEvent());
    });
  }

  @override
  Widget build(BuildContext context) => widget.child;
}
