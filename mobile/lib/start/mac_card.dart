import 'package:material_ui/material_ui.dart';

import '../api/mac_error.dart';
import '../connect/mac_link.dart';
import '../connect/reach.dart';
import '../models/work.dart';
import '../store/contents.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';

/// One Mac: how it's connected, and the goals running on it.
class MacCard extends StatefulWidget {
  const MacCard(this.store, {super.key});

  final MacStore store;

  @override
  State<MacCard> createState() => _MacCardState();
}

class _MacCardState extends State<MacCard> {
  late final Listing<GoalRow> _goals = widget.store.goals(GoalState.running);

  @override
  void dispose() {
    _goals.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'mac-${widget.store.id}',
    container: true,
    explicitChildNodes: true,
    child: Padding(
      padding: const EdgeInsets.symmetric(vertical: 16),
      child: ListenableBuilder(
        listenable: Listenable.merge([widget.store, _goals]),
        builder: (context, _) => Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Semantics(
              identifier: 'name',
              child: Text(widget.store.name, style: Theme.of(context).textTheme.titleLarge),
            ),
            Semantics(identifier: 'state', child: Text(_state(widget.store))),
            for (final goal in _goals.rows)
              Semantics(identifier: 'goal-${goal.ref}', child: Text('${goal.name}, ${goal.done} of ${goal.total}')),
          ],
        ),
      ),
    ),
  );
}

String _state(MacStore store) => switch (store.state) {
  Connected(way: Way.away) => 'Connected over Tailscale',
  Connected() => 'Connected',
  Off() || Looking() => 'Looking for it…',
  CantReach(:final why) => whyWords(why),
  OldApp(:final text) || OldMac(:final text) => text,
  Unpaired() => 'This phone was removed on the Mac',
};

String whyWords(WhyNot why) => switch (why) {
  WhyNot.away => 'Not on the same network as the Mac',
  WhyNot.noPermission => 'Allow Local Network for this app in Settings',
  WhyNot.notFound => "The Mac isn't on this network",
  WhyNot.noAnswer => "The Mac isn't answering",
};
