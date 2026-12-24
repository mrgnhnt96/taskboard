import '../models/json.dart';
import '../models/work.dart';
import 'picker.dart';

/// A picture or file that goes with something new. Its bytes are kept with the drafts.
class Attached {
  const Attached({
    required this.id,
    required this.name,
    required this.bytes,
    required this.sha256,
    required this.isPicture,
    this.isNamed = true,
    this.there,
  });

  factory Attached.of(Json json) => Attached(
    id: json['id']! as String,
    name: json['name']! as String,
    bytes: json['bytes']! as int,
    sha256: json['sha256']! as String,
    isPicture: json['picture'] as bool? ?? false,
    isNamed: json['named'] as bool? ?? true,
    there: switch (json['there']) {
      {'mac': final String mac, 'one': final Json one} => (mac: mac, one: Attachment(one)),
      _ => null,
    },
  );

  /// One that a Mac has already.
  factory Attached.there(Attachment one, String mac) => Attached(
    id: '$mac-${one.id}',
    name: one.title,
    bytes: 0,
    sha256: '',
    isPicture: false,
    isNamed: !_numbered.hasMatch(one.title),
    there: (mac: mac, one: one),
  );

  /// Names one that has no name of its own by the first number nothing in `others` has.
  factory Attached.picked(Picked picked, PickFrom from, Iterable<Attached> others) {
    final (:id, :name, :ending, :bytes, :sha256, :isPicture) = picked;
    final kind = !isPicture
        ? 'File'
        : from == PickFrom.paste
        ? 'Picture'
        : 'Photo';
    var number = 1;
    while (others.any((one) => one.title == '$kind $number')) {
      number++;
    }
    return Attached(
      id: id,
      name: name ?? (ending.isEmpty ? '$kind $number' : '$kind $number.$ending'),
      bytes: bytes,
      sha256: sha256,
      isPicture: isPicture,
      isNamed: name != null,
    );
  }

  /// Among the drafts.
  static const folder = 'attached';

  /// The most one thing takes, and the most bytes in each.
  static const most = 10, limit = 50 * _mega;

  static const _mega = 1024 * 1024;

  /// The names that are given here.
  static final _numbered = RegExp(r'^(File|Picture|Photo) \d+(\.\w+)?$');

  final String id;

  /// What the Mac keeps it as.
  final String name;
  final int bytes;

  /// The bytes', in lowercase hex.
  final String sha256;
  final bool isPicture;

  /// It came with its name. Any other got one here.
  final bool isNamed;

  /// Where it is when a Mac has it already. Its bytes aren't here then.
  final ({String mac, Attachment one})? there;

  String get file => '$folder/$id';

  /// What it's called on screen.
  String get title => isNamed ? name : name.split('.').first;

  /// The same in a sentence.
  String get said => isNamed ? '“$name”' : title;

  String get _ending => name.contains('.') ? name.split('.').last : '';

  /// As in `PDF · 2.1 MB`.
  String get about => [
    if (_ending.isNotEmpty && _ending.length < 6) _ending.toUpperCase() else if (there != null) 'File',
    if (there == null) sizeOf(bytes),
  ].join(' · ');

  static String sizeOf(int bytes) => switch (bytes / _mega) {
    // Never rounded down, so one that's just too big doesn't say it's as big as it may be.
    >= 10 && final size => '${size.ceil()} MB',
    >= 1 && final size => '${size.toStringAsFixed(1)} MB',
    _ => '${(bytes / 1024).ceil()} KB',
  };

  /// As in `2 pictures and 1 file`.
  static String count(Iterable<Attached> all) {
    final pictures = all.where((one) => one.isPicture).length, files = all.length - pictures;
    return [
      if (pictures > 0) pictures == 1 ? '1 picture' : '$pictures pictures',
      if (files > 0) files == 1 ? '1 file' : '$files files',
    ].join(' and ');
  }

  Json get json => {
    'id': id,
    'name': name,
    'bytes': bytes,
    'sha256': sha256,
    'picture': isPicture,
    'named': isNamed,
    if (there case (:final mac, :final one)?) 'there': {'mac': mac, 'one': one.json},
  };
}
