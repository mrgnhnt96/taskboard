import 'package:flutter/widgets.dart';

import '../screens/work/goal_page.dart';
import '../screens/work/issue_page.dart';
import '../screens/work/task_page.dart';
import '../theme/ref_links.dart';
import 'frame.dart';

/// The page of a task, a goal or a backlog item on one Mac, by its number.
Place placeOfRef(String mac, String ref) => switch (ref[0]) {
  'G' => GoalPlace(mac, ref),
  'B' => IssuePlace(mac, ref),
  _ => TaskPlace(mac, ref),
};

/// Numbers in the text under it open what they stand for on this Mac: each Mac has a `T12` of its own.
class RefsOn extends StatelessWidget {
  const RefsOn(this.mac, {super.key, this.own, required this.child});

  /// Its id. Null when the text can be about more than one.
  final String? mac;
  final String? own;
  final Widget child;

  @override
  Widget build(BuildContext context) => switch (mac) {
    final mac? => RefLinks(own: own, open: (ref) => Frame.read(context).push(placeOfRef(mac, ref)), child: child),
    null => RefLinks.none(child: child),
  };
}
