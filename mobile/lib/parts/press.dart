import 'package:flutter/semantics.dart';
import 'package:flutter/widgets.dart';

import '../theme/motion.dart';
import '../theme/palette.dart';
import '../theme/ref_links.dart';

/// Something to press. Everything that can be pressed goes through here, so each one has an identifier, reads as one
/// button to VoiceOver, and can be reached with a keyboard.
class Press extends StatefulWidget {
  const Press({
    super.key,
    required this.id,
    required this.onTap,
    required this.builder,
    this.onPress,
    this.label,
    this.value,
    this.hint,
    this.actions,
    this.isChosen,
    this.scale = 1,
    this.corner = 0,
    this.ringColor,
    this.role = SemanticsRole.none,
  });

  /// The Semantics identifier. mobile/README.md says how they're named.
  final String id;

  /// Null while it can't be done.
  final VoidCallback? onTap;
  final Widget Function(BuildContext context, bool isPressed) builder;

  /// Hears when a finger comes on it and goes, for what it only lies over.
  final ValueChanged<bool>? onPress;

  /// What VoiceOver says instead of the words inside.
  final String? label;

  /// What it holds now, and what a press does, for VoiceOver.
  final String? value;
  final String? hint;

  /// What else it does, where a finger would swipe.
  final Map<String, VoidCallback>? actions;

  /// Null when it isn't one of a set.
  final bool? isChosen;

  /// How far it gives way under the finger.
  final double scale;

  /// The corners of the ring around it when a keyboard is on it.
  final double corner;
  final Color? ringColor;

  /// What it is when it isn't a button, such as a tab.
  final SemanticsRole role;

  @override
  State<Press> createState() => _PressState();
}

class _PressState extends State<Press> {
  var _isPressed = false;
  var _hasRing = false;

  void _press(bool isPressed) {
    if (!mounted || isPressed == _isPressed) return;
    setState(() => _isPressed = isPressed);
    widget.onPress?.call(isPressed);
  }

  @override
  Widget build(BuildContext context) {
    final isEnabled = widget.onTap != null, isPressed = _isPressed && isEnabled;
    final isStill = Motion.isStill(context);
    Widget child = RefLinks.none(child: Builder(builder: (context) => widget.builder(context, isPressed)));
    if (widget.scale != 1) {
      child = AnimatedOpacity(
        opacity: isPressed && isStill ? .7 : 1,
        duration: Motion.press.duration,
        child: AnimatedScale(
          scale: isPressed && !isStill ? widget.scale : 1,
          duration: Motion.press.duration,
          curve: Motion.press.curve,
          child: child,
        ),
      );
    }
    if (widget.label != null) child = ExcludeSemantics(child: child);
    return MergeSemantics(
      child: Semantics(
        identifier: widget.id,
        container: true,
        button: widget.role == SemanticsRole.none,
        role: widget.role,
        enabled: isEnabled,
        selected: widget.isChosen,
        label: widget.label,
        value: widget.value,
        hint: widget.hint,
        customSemanticsActions: switch (widget.actions) {
          final actions? => {
            for (final MapEntry(:key, :value) in actions.entries) CustomSemanticsAction(label: key): value,
          },
          null => null,
        },
        child: FocusableActionDetector(
          enabled: isEnabled,
          onShowFocusHighlight: (hasRing) => setState(() => _hasRing = hasRing),
          actions: {ActivateIntent: CallbackAction<ActivateIntent>(onInvoke: (_) => widget.onTap?.call())},
          child: GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: widget.onTap,
            onTapDown: isEnabled ? (_) => _press(true) : null,
            onTapUp: isEnabled ? (_) => _press(false) : null,
            onTapCancel: isEnabled ? () => _press(false) : null,
            child: DecoratedBox(
              position: DecorationPosition.foreground,
              decoration: BoxDecoration(
                border: _hasRing
                    ? Border.all(color: widget.ringColor ?? Palette.of(context).primary, width: 2)
                    : null,
                borderRadius: BorderRadius.circular(widget.corner),
              ),
              child: child,
            ),
          ),
        ),
      ),
    );
  }
}
