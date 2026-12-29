import 'package:flutter/widgets.dart';

import '../../needs/matter.dart';
import '../../parts/sheet.dart';
import '../../parts/rows.dart';
import '../../theme/metrics.dart';
import 'form_sheet.dart';
import 'reply_files.dart';

/// Asks what should change in a design.
Future<void> openSendBack(BuildContext context, Matter matter) => openSheet(
  context,
  (context) => FormSheet(
    'Send back',
    id: 'send-back',
    label: 'What should change',
    words: matter.draft.note,
    lines: 8,
    missing: 'Say what should change, so the agent has something to work from.',
    verb: 'Send back',
    onTyped: (note) => matter.draft = matter.draft.copyWith(note: note),
    onSave: matter.sendBack,
    more: [ReplyFiles(matter, padding: Sides.of(context) + const EdgeInsets.only(top: Space.item))],
  ),
);
