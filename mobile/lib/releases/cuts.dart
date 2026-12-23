import 'package:flutter/widgets.dart';

import '../api/mac_error.dart';
import '../api/read.dart';
import '../frame/frame.dart';
import '../models/mac.dart';
import '../models/releases.dart';
import '../store/contents.dart';
import '../store/detail.dart';
import '../store/listing.dart';
import '../store/mac_store.dart';
import 'cut.dart';
import 'release_contents.dart';

/// A project that has releases, on one Mac.
class Shop {
  const Shop(this.mac, this.project, this.page);

  final MacStore mac;
  final String project;
  final Detail<Releases> page;

  Releases? get releases => page.value;

  /// Two Macs can have the same project.
  String get id => '${mac.id} $project';
}

/// The releases under the newest ones, which are read when the owner asks for them.
class Older extends ChangeNotifier {
  final _seen = <int, MadeRelease>{};
  bool? _hasMore;
  var _isLoading = false;
  var _isOver = false;

  bool get isLoading => _isLoading;
  bool hasMore(Releases newest) => _hasMore ?? newest.more ?? false;

  /// Those the newest don't have any more, as they moved on when another came out.
  List<Cut> under(Releases newest) {
    final last = newest.releases?.lastOrNull?.id;
    if (last == null) return const [];
    return [
      for (final id in _seen.keys.where((id) => id < last).toList()..sort((one, other) => other.compareTo(one)))
        Cut.made(_seen[id]!),
    ];
  }

  Future<void> show(MacStore mac, Releases newest) async {
    final shown = newest.releases ?? const [];
    if (_isLoading || shown.isEmpty) return;
    _seen.addAll({for (final one in shown) one.id: one});
    _isLoading = true;
    notifyListeners();
    try {
      final before = _seen.keys.reduce((one, other) => one < other ? one : other);
      final page = await mac.read(Read.releases(project: newest.project ?? '', before: before));
      _seen.addAll({for (final one in page.releases ?? const <MadeRelease>[]) one.id: one});
      _hasMore = page.more ?? false;
    } on MacError {
      // The link stays, and the page says that the Mac can't be reached.
    }
    _isLoading = false;
    if (!_isOver) notifyListeners();
  }

  @override
  void dispose() {
    _isOver = true;
    super.dispose();
  }
}

/// The releases of every project that has them, on the Macs that are shown.
class Cuts extends ChangeNotifier {
  final _projects = <MacStore, Listing<Project>>{};
  final _releases = <(MacStore, String), Detail<Releases>>{};
  final _contents = <(MacStore, String), ReleaseContents>{};
  final _older = <(MacStore, String), Older>{};
  var _macs = <MacStore>[];

  void follow(List<MacStore> macs) {
    _macs = macs;
    for (final mac in [..._projects.keys]) {
      if (!macs.contains(mac)) _projects.remove(mac)!.dispose();
    }
    for (final mac in macs) {
      _projects[mac] ??= mac.projects()..addListener(_changed);
    }
    _match();
  }

  void _changed() {
    _match();
    notifyListeners();
  }

  void _match() {
    final wanted = {
      for (final MapEntry(key: mac, value: projects) in _projects.entries)
        for (final project in projects.rows)
          if (project.releases) (mac, project.name),
    };
    for (final one in [..._releases.keys]) {
      if (wanted.contains(one)) continue;
      _releases.remove(one)!.dispose();
      _contents.remove(one)?.dispose();
      _older.remove(one)?.dispose();
    }
    for (final one in wanted) {
      _releases[one] ??= one.$1.releases(one.$2)..addListener(notifyListeners);
    }
    for (final projects in _projects.values) {
      if (projects.hasMore) projects.more().ignore();
    }
  }

  /// In the order of the Macs, then by name.
  List<Shop> get shops => [
    for (final MapEntry(key: (mac, project), value: page) in _releases.entries) Shop(mac, project, page),
  ]..sort(
    (one, other) => switch (_macs.indexOf(one.mac).compareTo(_macs.indexOf(other.mac))) {
      0 => one.project.compareTo(other.project),
      final order => order,
    },
  );

  /// What isn't released yet. It's read once it's shown.
  ReleaseContents contentsOf(Shop shop) => _contents[(shop.mac, shop.project)] ??= ReleaseContents(
    shop.mac,
    of: 'unreleased',
    project: shop.project,
  )..addListener(notifyListeners);

  Older olderOf(Shop shop) => _older[(shop.mac, shop.project)] ??= Older()..addListener(notifyListeners);

  List<CutOn> get now => [
    for (final shop in shops)
      if (shop.releases?.current case final cut?) (mac: shop.mac, cut: cut),
  ]..sort((one, other) => one.cut.state.index.compareTo(other.cut.state.index));

  /// A first read is on its way.
  bool get isLoading => _projects.entries.any(
    (one) => !one.value.isLoaded && !one.value.isUnreadable && one.key.isConnected,
  );

  /// Some Mac never said which projects have releases.
  bool get isUnknown => _projects.values.any((projects) => !projects.isLoaded);

  Future<void> refresh() => Future.wait([
    for (final projects in _projects.values) projects.refresh(),
    for (final releases in _releases.values) releases.refresh(),
    for (final contents in _contents.values) contents.refresh(),
  ]);

  @override
  void dispose() {
    for (final one in <ChangeNotifier>[
      ..._projects.values,
      ..._releases.values,
      ..._contents.values,
      ..._older.values,
    ]) {
      one.dispose();
    }
    super.dispose();
  }
}

/// Keeps [Cuts] to the Macs that are shown.
class FollowingCuts extends StatefulWidget {
  const FollowingCuts({super.key, required this.builder});

  final Widget Function(BuildContext context, Cuts cuts) builder;

  @override
  State<FollowingCuts> createState() => _FollowingCutsState();
}

class _FollowingCutsState extends State<FollowingCuts> {
  final _cuts = Cuts();

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    _cuts.follow(Frame.of(context).shown);
  }

  @override
  void dispose() {
    _cuts.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) =>
      ListenableBuilder(listenable: _cuts, builder: (context, _) => widget.builder(context, _cuts));
}
