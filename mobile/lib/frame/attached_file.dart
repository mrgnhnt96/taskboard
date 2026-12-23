import 'package:flutter/foundation.dart';

import '../api/call.dart';
import '../api/mac_error.dart';
import '../models/work.dart';
import '../native/phone.dart';
import '../needs/doing.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';

/// Opens what's attached: a link in a browser, and a file over the app once it came from its Mac, one at a time.
class AttachedFile extends ChangeNotifier {
  int? _opening;
  ({int of, String words, bool canTryAgain})? _trouble;
  var _isGone = false;

  /// The attachment that's on its way.
  int? get opening => _opening;

  /// Why one didn't open.
  ({int of, String words, bool canTryAgain})? get trouble => _trouble;

  Future<void> open(Attachment one, MacStore mac) async {
    if (one.url case final url?) return Phone.open(url);
    final file = one.file;
    if (file == null || _opening == one.id) return;
    _opening = one.id;
    _trouble = null;
    Haptic.press.play();
    notifyListeners();
    try {
      final answer = await mac.send(Call(target: file));
      if (_isGone || _opening != one.id) return;
      _opening = null;
      notifyListeners();
      final isShown = await Phone.show(
        Uint8List.fromList(answer.body),
        title: one.title,
        mime: answer.header('Content-Type') ?? '',
      );
      if (!isShown) _fail(one, 'Not opened. This iPhone couldn’t save it.');
    } on MacError catch (error) {
      if (_isGone || _opening != one.id) return;
      _opening = null;
      switch (error) {
        case Refused(code: RefusalCode.tooBig):
          _fail(one, 'Too big to open here. Open it on ${mac.name}.', canTryAgain: false);
        case _:
          _fail(one, '${Doing.open.undone}. ${error.why(mac) ?? ''}'.trim());
      }
    }
  }

  void _fail(Attachment one, String words, {bool canTryAgain = true}) {
    if (_isGone) return;
    _trouble = (of: one.id, words: words, canTryAgain: canTryAgain);
    Haptic.refused.play();
    notifyListeners();
  }

  @override
  void dispose() {
    _isGone = true;
    super.dispose();
  }
}
