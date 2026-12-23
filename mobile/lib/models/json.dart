import 'package:flutter/foundation.dart';

typedef Json = Map<String, Object?>;

/// Something the Mac said. It keeps the words it came in, so what this app doesn't know yet is still there when it's
/// saved. Reading one throws when a field that has to be there isn't.
@immutable
abstract class Model {
  const Model(this.json);

  final Json json;

  @override
  bool operator ==(Object other) => other is Model && other.runtimeType == runtimeType && sameJson(json, other.json);

  @override
  int get hashCode => Object.hashAll([for (final value in json.values) if (value is! Map && value is! List) value]);

  @override
  String toString() => '$runtimeType$json';
}

/// A row in a list the event stream keeps up to date.
abstract class Row extends Model {
  const Row(super.json);

  Object get id;
}

/// Whether two pieces of JSON say the same.
bool sameJson(Object? one, Object? other) => switch ((one, other)) {
  (final Map<Object?, Object?> one, final Map<Object?, Object?> other) =>
    one.length == other.length && one.entries.every((entry) => other.containsKey(entry.key) && sameJson(entry.value, other[entry.key])),
  (final List<Object?> one, final List<Object?> other) =>
    one.length == other.length && one.indexed.every((item) => sameJson(item.$2, other[item.$1])),
  _ => one == other,
};

/// The enum value the Mac's `snake_case` word stands for. The Mac may add words: one this app doesn't know reads as
/// `unknown`, never as a failure.
T wordOf<T extends Enum>(List<T> all, Object? word, T unknown) {
  for (final one in all) {
    if (one != unknown && wordFor(one) == word) return one;
  }
  return unknown;
}

/// The Mac's word for an enum value: `try_again` for `tryAgain`, and `new` for `new_`, as Dart keeps `new` to itself.
String wordFor(Enum value) =>
    value.name.replaceAll('_', '').replaceAllMapped(_capital, (match) => '_${match[0]!.toLowerCase()}');
final _capital = RegExp('[A-Z]');

DateTime dateOf(Object? json) => DateTime.parse(json! as String);
DateTime? maybeDate(Object? json) => json == null ? null : dateOf(json);
T? maybe<T>(Object? json, T Function(Json) read) => json == null ? null : read(json as Json);
List<T> listOf<T>(Object? json, T Function(Json) read) => [for (final one in json! as List<Object?>) read(one! as Json)];
List<T>? maybeList<T>(Object? json, T Function(Json) read) => json == null ? null : listOf(json, read);
List<String> textsOf(Object? json) => [for (final one in json! as List<Object?>) one! as String];
List<String>? maybeTexts(Object? json) => json == null ? null : textsOf(json);

/// One page of a list.
class Paged<T extends Model> {
  const Paged({required this.items, required this.total, this.next});

  Paged.from(Json json, T Function(Json) item)
    : items = listOf(json['items'], item),
      total = json['total']! as int,
      next = json['next'] as String?;

  final List<T> items;
  final int total;

  /// What to ask for the next page with. Null on the last one.
  final String? next;

  Json toJson() => {
    'items': [for (final item in items) item.json],
    'total': total,
    'next': next,
  };
}
