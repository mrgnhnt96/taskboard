import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../connect/pair_link.dart';
import '../connect/pair_session.dart';
import '../store/macs.dart';
import 'mac_card.dart';
import 'opened.dart';
import 'pairing.dart';

/// The plain first screen: the Macs this phone is connected to, and connecting one from a link.
class StartPage extends StatefulWidget {
  const StartPage(this.opened, {super.key, required this.link});

  final Opened opened;

  /// A pairing link that was opened. It's taken from here once it's followed.
  final ValueNotifier<String?> link;

  @override
  State<StartPage> createState() => _StartPageState();
}

class _StartPageState extends State<StartPage> {
  final _field = TextEditingController();
  PairSession? _session;
  String? _problem;

  Macs get _macs => widget.opened.macs;

  @override
  void initState() {
    super.initState();
    widget.link.addListener(_followLink);
    _followLink();
  }

  void _followLink() {
    final link = widget.link.value;
    if (link == null) return;
    scheduleMicrotask(() {
      if (!mounted || widget.link.value != link) return;
      widget.link.value = null;
      unawaited(_pair(link));
    });
  }

  Future<void> _pair(String text) async {
    _session?.dispose();
    setState(() => _session = _problem = null);
    final PairLink link;
    try {
      link = PairLink(text);
    } on PairLinkProblem catch (problem) {
      return setState(() => _problem = words(problem));
    }
    final world = _macs.world;
    final session = PairSession(
      link,
      phoneName: widget.opened.phoneName,
      model: widget.opened.model,
      keyStore: world.keys,
      wire: world.wire(link.cert),
      surroundings: world.surroundings,
      pace: world.pace,
    );
    setState(() => _session = session);
    await session.run();
    if (session != _session) return;
    if (session.made case final made?) {
      try {
        await _macs.add(made.saved, made.keys);
      } on Exception {
        _problem = "The keys couldn't be saved. Unlock the phone and try again.";
      }
      if (!mounted) return;
      session.dispose();
      _field.clear();
      setState(() => _session = null);
    }
  }

  @override
  void dispose() {
    widget.link.removeListener(_followLink);
    _session?.dispose();
    _field.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => Semantics(
    identifier: 'page-macs',
    container: true,
    explicitChildNodes: true,
    child: Scaffold(
      appBar: AppBar(title: const Text('Macs')),
      body: SafeArea(
        child: ListenableBuilder(
          listenable: _macs,
          builder: (context, _) => Semantics(
            identifier: 'list-macs',
            container: true,
            explicitChildNodes: true,
            child: ListView(
              padding: const EdgeInsets.all(16),
              children: [
                if (kDebugMode) _linkField(),
                if (_problem case final problem?) Semantics(identifier: 'pair-problem', child: Text(problem)),
                if (_session case final session?) Pairing(session),
                for (final store in _macs.all) MacCard(store, key: ObjectKey(store)),
              ],
            ),
          ),
        ),
      ),
    ),
  );

  /// A simulator has no camera to read the Mac's code with.
  Widget _linkField() => Row(
    children: [
      Expanded(
        child: Semantics(
          identifier: 'pair-link',
          child: TextField(
            controller: _field,
            autocorrect: false,
            decoration: const InputDecoration(labelText: 'Pairing link'),
            onSubmitted: _pair,
          ),
        ),
      ),
      Semantics(
        identifier: 'pair-start',
        child: TextButton(onPressed: () => _pair(_field.text), child: const Text('Connect')),
      ),
    ],
  );
}
