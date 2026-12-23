import 'package:material_ui/material_ui.dart';

import '../api/mac_error.dart';
import '../connect/pair_link.dart';
import '../connect/pair_session.dart';
import 'mac_card.dart';

/// How connecting a Mac goes, with the digits that both screens show.
class Pairing extends StatelessWidget {
  const Pairing(this.session, {super.key});

  final PairSession session;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: session,
    builder: (context, _) => Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Semantics(
          identifier: 'pairing',
          child: Text(switch (session.step) {
            PairConnecting() => 'Connecting to ${session.link.name}…',
            PairConfirm() => 'Confirm these digits on ${session.link.name}',
            Paired() => 'Connected',
            PairFailed(:final problem) => pairWords(problem),
          }),
        ),
        if (session.step case PairConfirm(:final check))
          Semantics(
            identifier: 'check-number',
            child: Text(
              '${check.substring(0, 3)} ${check.substring(3)}',
              style: const TextStyle(fontFamily: 'JetBrains Mono', fontSize: 40),
            ),
          ),
      ],
    ),
  );
}

String words(PairLinkProblem problem) => switch (problem) {
  PairLinkProblem.notALink => "That isn't a pairing link.",
  PairLinkProblem.newer => 'That link needs a newer version of this app.',
  PairLinkProblem.refused => "This app can't use that link.",
};

String pairWords(PairProblem problem) => switch (problem.kind) {
  PairTrouble.unreachable => whyWords(problem.why ?? WhyNot.noAnswer),
  PairTrouble.refused || PairTrouble.declined || PairTrouble.expired => problem.text,
  PairTrouble.checkDiffers => 'The Mac shows other digits than this phone. Try again on a network you trust.',
  PairTrouble.faceCancelled => 'Connecting needs Face ID.',
  PairTrouble.faceUnavailable => 'Turn on Face ID for this app in Settings.',
  PairTrouble.keys => "This phone couldn't make its keys.",
  PairTrouble.lost => 'The Mac stopped answering.',
};
