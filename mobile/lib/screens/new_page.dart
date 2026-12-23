import 'package:flutter/widgets.dart';

import '../frame/frame.dart';
import '../frame/new_menu.dart';
import '../frame/page_frame.dart';

/// Where something new is written.
class NewPlace extends Place {
  const NewPlace(this.thing);

  final NewThing thing;

  @override
  FrameTab get tab => switch (thing) {
    NewThing.task || NewThing.goal => FrameTab.goals,
    NewThing.idea || NewThing.backlog => FrameTab.ideas,
  };

  @override
  Widget page(BuildContext context) {
    final title = 'New ${thing.title.toLowerCase()}';
    return PageFrame(
      id: 'new-${thing.name}',
      title: title,
      leave: Leave.cancel,
      hasSearch: false,
      macs: Frame.of(context).shown,
      head: PageHead(title: title),
      slivers: const [],
    );
  }
}
