import 'package:flutter/foundation.dart';

import '../api/act.dart';
import '../api/mac_error.dart';
import '../models/releases.dart';
import '../needs/deed.dart';
import '../needs/doing.dart';
import '../store/mac_store.dart';
import '../theme/motion.dart';
import 'cut.dart';

/// What stands in the way of cutting it.
enum CutTrouble { noName, taken, noGoal }

/// Which form it is: one for a project, and one for each release that's cut again.
typedef CutKey = ({String mac, String project, String? again});

/// A release that's being set up. It's kept while the owner looks elsewhere, until it's cut or another release came out.
class CutForm extends ChangeNotifier {
  CutForm(this.project, {String? again, String? notes}) : _again = again, _name = again ?? '', _notes = notes ?? '' {
    _firstNotes = _notes;
    deed.addListener(notifyListeners);
  }

  final String project;

  /// The name of the one that failed.
  final String? _again;
  final deed = Deed();
  late final String _firstNotes;
  String _name;
  String _notes;
  var _waits = false;
  final _goals = <String>[];
  CutTrouble? _trouble;
  var _isNamed = false;

  /// The project's newest release when the form was begun.
  ({String? ref})? _basis;

  /// What was sent without an answer. Sent again as it was, the Mac cuts it only once.
  ({_Asked asked, Act<void> act})? _unanswered;

  String get name => _name;
  String get notes => _notes;

  /// It's cut once the chosen goals finish, not now.
  bool get waits => _waits;
  List<String> get goals => List.unmodifiable(_goals);
  CutTrouble? get trouble => _trouble;
  bool get isSending => deed.doing != null;

  /// What's wrong with its name.
  String? get nameTrouble => switch (_trouble) {
    CutTrouble.noName => 'Give it a name.',
    CutTrouble.taken => '${_name.trim()} is already out. Pick another name.',
    CutTrouble.noGoal || null => null,
  };

  set name(String name) {
    if (name == _name) return;
    _name = name;
    _isNamed = true;
    if (_trouble != CutTrouble.noGoal) _trouble = null;
    notifyListeners();
  }

  set notes(String notes) {
    if (notes == _notes) return;
    _notes = notes;
    notifyListeners();
  }

  set waits(bool waits) {
    if (waits == _waits) return;
    _waits = waits;
    if (_trouble == CutTrouble.noGoal) _trouble = null;
    notifyListeners();
  }

  void choose(String goal) {
    if (!_goals.remove(goal)) _goals.add(goal);
    if (_trouble == CutTrouble.noGoal) _trouble = null;
    notifyListeners();
  }

  /// Lets go of goals that finished meanwhile.
  void keep(Set<String> running) {
    final count = _goals.length;
    _goals.retainWhere(running.contains);
    if (_goals.length != count) notifyListeners();
  }

  String get verb {
    if (_waits) return _goals.length > 1 ? 'Cut it when they finish' : 'Cut it when it finishes';
    final name = _name.trim();
    return name.isEmpty ? 'Cut it' : 'Cut $name';
  }

  /// What the project has now. Tells the name of the one that was sent without an answer, when it turns out it's there.
  String? take(Releases releases) {
    if (isSending) return null;
    if (_unanswered case (asked: _Asked(:final name), act: _)?) {
      final sent = releases.cut(name: name);
      if (sent != null && sent.state != CutState.failed) return name;
    }
    final newest = releases.releases?.firstOrNull?.ref;
    if (_basis == null) {
      _basis = (ref: newest);
      if (!_isNamed) _name = _again ?? releases.nextName;
    } else if (_basis!.ref != newest) {
      _basis = (ref: newest);
      _name = _again ?? releases.nextName;
      _notes = _firstNotes;
      _isNamed = _waits = false;
      _goals.clear();
      _trouble = null;
      _unanswered = null;
      deed.forget();
    } else {
      return null;
    }
    notifyListeners();
    return null;
  }

  CutTrouble? check(Releases? releases) {
    final name = _name.trim();
    if (name.isEmpty) return CutTrouble.noName;
    final isOut = releases?.releases?.any((one) => one.name == name && one.failedAt == null) ?? false;
    if (isOut) return CutTrouble.taken;
    return _waits && _goals.isEmpty ? CutTrouble.noGoal : null;
  }

  /// Asks for it, and hands over the name the Mac took.
  Future<void> cut(MacStore mac, Releases? releases, {required ValueSetter<String> then}) async {
    if (isSending) return;
    _trouble = check(releases);
    if (_trouble != null) {
      Haptic.refused.play();
      deed.forget();
      return notifyListeners();
    }
    final name = _name.trim(), notes = _notes.trim(), after = _waits ? [..._goals] : null;
    final asked = _Asked(name, notes, after);
    final act = switch (_unanswered) {
      (asked: final before, :final act)? when before.isSameAs(asked) => act,
      _ => Act.cutRelease(name, project: project, notes: notes.isEmpty ? null : notes, after: after),
    };
    _unanswered = null;
    await deed.ask(
      after == null ? Doing.cut : Doing.cutLater,
      act,
      mac,
      caught: (error) {
        if (error == Trouble.lost) _unanswered = (asked: asked, act: act);
        return false;
      },
      then: (_) {
        Haptic.sent.play();
        then(name);
      },
    );
  }

  @override
  void dispose() {
    deed.dispose();
    super.dispose();
  }
}

/// What a cut was asked with.
class _Asked {
  const _Asked(this.name, this.notes, this.after);

  final String name;
  final String notes;

  /// Null for now.
  final List<String>? after;

  bool isSameAs(_Asked other) => name == other.name && notes == other.notes && listEquals(after, other.after);
}

/// Every release that's being set up.
class CutForms {
  final _forms = <CutKey, CutForm>{};

  CutForm at(CutKey key, {String? notes}) =>
      _forms[key] ??= CutForm(key.project, again: key.again, notes: notes);

  void drop(CutKey key) => _forms.remove(key);
}
