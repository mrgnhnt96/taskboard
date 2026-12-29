import 'package:flutter/widgets.dart';

import '../alerts/alert.dart';
import '../alerts/notifications.dart';
import '../compose/drafts.dart';
import '../connecting/connect_flow.dart';
import '../needs/needs_desk.dart';
import '../parts/undo_bar.dart';
import '../releases/cut_form.dart';
import '../screens/compose/compose_page.dart';
import '../screens/notice_page.dart';
import '../screens/search_page.dart';
import '../store/mac_store.dart';
import '../store/macs.dart';
import '../store/settings.dart';
import '../theme/glyph.dart';
import '../work/dropped.dart';
import 'lost.dart';
import 'new_menu.dart';

enum FrameTab {
  needs('Needs me', Glyph.needs),
  goals('Goals', Glyph.goals),
  ideas('Ideas', Glyph.ideas);

  const FrameTab(this.title, this.glyph);

  final String title;
  final Glyph glyph;
}

/// Something that can be open: a goal, the backlog, a search. Each screen brings its own.
abstract class Place {
  const Place();

  /// The tab it opens in when it comes from outside, as from a notification.
  FrameTab get tab;

  /// The one Mac it's on, by its id.
  String? get mac => null;

  /// The number of what it's about, as in `T12`.
  String? get ref => null;

  /// It's a list like a tab's own, so the tabs stay.
  bool get keepsTabs => false;

  Widget page(BuildContext context);
}

/// A [Place] that's open. The same one can be open twice.
class Open {
  Open(this.place);
  Place place;
}

/// Where the owner is in the app, and what's open over it.
class Frame extends ChangeNotifier {
  Frame(this.macs, {required this._phoneName, required this._model, required AlertCentre alerts})
    : settings = Settings(macs.world.records),
      drafts = Drafts(macs.world.drafts) {
    macs.addListener(_macsChanged);
    _macsChanged();
    notifications = Notifications(
      macs,
      settings,
      alerts,
      open: (alert) {
        final (:place, :over) = placeOf(alert);
        open(place, over: over);
      },
    )..start();
  }

  static const _tailscale = 'tailscale-offered';

  static Frame of(BuildContext context) =>
      context.dependOnInheritedWidgetOfExactType<FrameScope>()!.notifier!;

  /// For what's done when something is pressed.
  static Frame read(BuildContext context) => context.getInheritedWidgetOfExactType<FrameScope>()!.notifier!;

  final Macs macs;
  final Settings settings;

  /// What's written and not sent.
  final Drafts drafts;

  final _filters = <FrameTab, Spot>{};

  /// Releases that are set up and not cut.
  final cutForms = CutForms();

  /// What was dropped from the backlogs here.
  late final droppedIssues = DroppedList(settings);

  /// What waits on the owner. The list and every item's page show the same.
  late final needsDesk = NeedsDesk(settings, drafts: drafts, picker: macs.world.picker)..didAct = _forgetUndos;
  late final Notifications notifications;
  final String _phoneName;
  final String _model;

  /// Closes the sheets, which are the navigator's.
  VoidCallback closeSheets = () {};

  /// Opens the Macs sheet on one Mac, once its name and picture are done with.
  void Function(MacStore mac) openMac = (_) {};

  var _tab = FrameTab.needs;
  final _open = {for (final tab in FrameTab.values) tab: <Open>[]};
  final _tops = {for (final tab in FrameTab.values) tab: ValueNotifier(0)};
  var _undos = <Undo>[];
  var _isMenuOpen = false;
  ConnectFlow? _connecting;
  String? _chosen;

  // Macs

  void _macsChanged() {
    if (!macs.isLocked) {
      for (final open in _open.values) {
        open.removeWhere((page) => switch (page.place.mac) {
          final mac? => macs[mac] == null,
          null => false,
        });
      }
    }
    // The last one may have been removed. Without a Mac there's nothing else to show.
    macs.all.isEmpty && !macs.isLocked && _connecting == null ? connect() : notifyListeners();
  }

  /// The one Mac every tab is about. Null for all of them.
  MacStore? get only => switch (_chosen) {
    final chosen? when macs.all.length > 1 => macs[chosen],
    _ => null,
  };

  /// The Macs whose work is on the screen.
  List<MacStore> get shown => switch (only) {
    final only? => [only],
    null => macs.all,
  };

  /// What waits on the owner, on the Macs that are shown.
  int get needs => shown.fold(0, (sum, mac) => sum + (mac.mac?.needs ?? 0));

  /// Which Mac a row is on, when there's more than one it could be.
  String? nameOf(MacStore mac) => shown.length > 1 ? mac.name : null;

  void showOnly(MacStore? mac) {
    _chosen = mac?.id;
    notifyListeners();
  }

  // Lost connections

  bool get offersTailscale => settings[_tailscale] != true;

  List<Lost> lostOf(List<MacStore> macs, {bool? offersTailscale}) =>
      Lost.about([for (final mac in macs) Reading.of(mac)], offersTailscale: offersTailscale ?? this.offersTailscale);

  /// It's offered once, whichever way the owner answers.
  void tailscaleWasOffered() {
    if (!offersTailscale) return;
    settings[_tailscale] = true;
    notifyListeners();
  }

  void tryAgain(List<String> ids) {
    for (final id in ids) {
      macs[id]?.tryNow();
    }
  }

  // Connecting

  /// A Mac is being connected, over everything else. Always there while there's no Mac.
  ConnectFlow? get connecting => _connecting;

  /// `again` is the name of the Mac that no longer knows this iPhone, when it's for that one.
  void connect({String? again}) {
    closeSheets();
    _isMenuOpen = false;
    _connecting?.dispose();
    _connecting = ConnectFlow(macs, phoneName: _phoneName, model: _model, lapsed: again);
    notifyListeners();
  }

  /// Done, or not after all.
  void endConnecting() {
    _connecting?.dispose();
    _connecting = null;
    macs.all.isEmpty && !macs.isLocked ? connect() : notifyListeners();
  }

  /// A pairing link from outside, since a simulator has no camera.
  void follow(String link) {
    connect();
    _connecting!.found(link);
  }

  // Tabs and pages

  FrameTab get tab => _tab;

  /// What's open in a tab, on top of its list.
  List<Open> openIn(FrameTab tab) => List.unmodifiable(_open[tab]!);

  /// Counts the taps on the tab that's already open, which bring its list back to the top.
  ValueNotifier<int> topsOf(FrameTab tab) => _tops[tab]!;

  bool get showsTabs => _open[_tab]!.lastOrNull?.place.keepsTabs ?? true;

  void go(FrameTab tab) {
    if (tab == _tab) {
      if (_open[tab]!.isEmpty) _tops[tab]!.value += 1;
      _open[tab]!.clear();
    } else {
      _tab = tab;
      // What can be undone is about the list that was just left.
      _undos = [];
    }
    notifyListeners();
  }

  /// Opens a page on top of what's open in this tab.
  void push(Place place) {
    _open[_tab]!.add(Open(place));
    notifyListeners();
  }

  /// Opens Search over the page. It starts on the Macs the app shows, and what's chosen there stays there.
  /// `words` are looked for at once.
  void search({String words = ''}) => push(SearchPlace(only: only, over: openIn(tab).lastOrNull?.place, on: tab, words: words));

  /// Where something new goes: the project on the screen, or else the one used last whose Mac answers.
  Spot? get here {
    if (filterOf(_tab) ?? filterOf(FrameTab.goals) case final on?) return on;
    final used = drafts.used.where((one) => _macOf(one) != null);
    return used.where((one) => !_macOf(one)!.isGone).firstOrNull ?? used.firstOrNull;
  }

  MacStore? _macOf(Spot spot) => shown.where((mac) => mac.id == spot.mac).firstOrNull;

  /// The project that a tab's list is kept to. One on a Mac that isn't shown waits until it is.
  Spot? filterOf(FrameTab tab) => switch (_filters[tab]) {
    final spot? when _macOf(spot) != null => spot,
    _ => null,
  };

  void keepTo(FrameTab tab, Spot? spot) {
    if (_filters[tab] == spot) return;
    spot == null ? _filters.remove(tab) : _filters[tab] = spot;
    notifyListeners();
  }

  /// Shows the goals of one project, wherever the owner is: the list itself, from its top, with nothing open over it.
  void showGoalsOf(Spot spot) {
    // Search can have led to a Mac that isn't shown.
    if (_chosen != null) _chosen = spot.mac;
    if (_tab != FrameTab.goals) _undos = [];
    _tab = FrameTab.goals;
    _filters[_tab] = spot;
    _open[_tab]!.clear();
    _tops[_tab]!.value += 1;
    notifyListeners();
  }

  /// Without telling anybody: the list is going away.
  void forgetFilter(FrameTab tab) => _filters.remove(tab);

  /// Goals is kept to another project than this one.
  bool hides(Spot spot) => switch (filterOf(FrameTab.goals)) {
    final on? => on != spot,
    null => false,
  };

  void make(NewThing thing) => write(drafts.at(thing, here));

  void write(Draft draft) => push(NewPlace(draft));

  /// Opens a page where the last one was.
  void replace(Place place) {
    if (_open[_tab]! case final open when open.isNotEmpty) open.removeLast();
    push(place);
  }

  /// Shows another place on the page of `from`, wherever that is. The page itself stays.
  void turn(Place from, Place to) {
    for (final open in _open.values) {
      for (final page in open) {
        if (identical(page.place, from)) page.place = to;
      }
    }
    notifyListeners();
  }

  void pop() {
    if (_open[_tab]! case final open when open.isNotEmpty) {
      open.removeLast();
      notifyListeners();
    }
  }

  /// Closes a page that's done, whatever has been opened over it since.
  void close(Place place) {
    for (final open in _open.values) {
      open.removeWhere((page) => identical(page.place, place));
    }
    notifyListeners();
  }

  /// It was swiped away.
  void wentAway(FrameTab tab, Open page) {
    if (_open[tab]!.remove(page)) notifyListeners();
  }

  /// Opens what a notification is about, over whatever was open. `over` are the pages Back goes to.
  void open(Place place, {List<Place> over = const []}) {
    macs.unlock();
    if (place.mac case final mac?) {
      if (macs[mac] == null) return;
      if (_chosen != null) _chosen = mac;
    }
    closeSheets();
    _isMenuOpen = false;
    _connecting?.dispose();
    _connecting = null;
    if (place.tab != _tab) _undos = [];
    _tab = place.tab;
    _open[_tab] = [for (final under in over) Open(under), Open(place)];
    notifyListeners();
  }

  // New

  bool get isMenuOpen => _isMenuOpen;
  set isMenuOpen(bool isOpen) {
    if (isOpen == _isMenuOpen) return;
    _isMenuOpen = isOpen;
    notifyListeners();
  }

  // Undo

  List<Undo> get undos => List.unmodifiable(_undos);

  void offer(Undo undo) {
    _undos = [..._undos, undo];
    notifyListeners();
  }

  /// Something else was done since.
  void _forgetUndos() {
    if (_undos.isEmpty) return;
    _undos = [];
    notifyListeners();
  }

  void drop(Undo undo) {
    _undos = [
      for (final one in _undos)
        if (!identical(one, undo)) one,
    ];
    notifyListeners();
  }

  @override
  void dispose() {
    macs.removeListener(_macsChanged);
    needsDesk.dispose();
    notifications.dispose();
    droppedIssues.dispose();
    _connecting?.dispose();
    for (final tops in _tops.values) {
      tops.dispose();
    }
    super.dispose();
  }
}

/// Brings the [Frame] to every page and sheet.
class FrameScope extends InheritedNotifier<Frame> {
  const FrameScope({super.key, required Frame frame, required super.child}) : super(notifier: frame);
}
