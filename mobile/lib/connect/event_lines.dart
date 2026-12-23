import 'dart:convert';
import 'dart:typed_data';

/// One event as it came: its id if it has one, its kind and its line of JSON.
typedef RawEvent = ({String? id, String event, String data});

/// Reads `text/event-stream` a piece at a time, wherever the pieces are cut.
class EventLines {
  final _line = BytesBuilder(copy: true);
  String? _id;
  String? _event;
  final _data = <String>[];

  List<RawEvent> read(List<int> piece) {
    final events = <RawEvent>[];
    var from = 0;
    while (true) {
      final end = piece.indexOf(10, from);
      if (end < 0) break;
      _line.add(piece.sublist(from, end));
      final line = utf8.decode(_line.takeBytes(), allowMalformed: true);
      final event = _end(line.endsWith('\r') ? line.substring(0, line.length - 1) : line);
      if (event != null) events.add(event);
      from = end + 1;
    }
    _line.add(piece.sublist(from));
    return events;
  }

  RawEvent? _end(String line) {
    if (line.isEmpty) {
      final said = _data.isEmpty ? null : (id: _id, event: _event ?? 'message', data: _data.join('\n'));
      _id = _event = null;
      _data.clear();
      return said;
    }
    final colon = line.indexOf(':');
    if (colon < 1) return null;
    final value = line.substring(line.startsWith(' ', colon + 1) ? colon + 2 : colon + 1);
    switch (line.substring(0, colon)) {
      case 'id':
        _id = value;
      case 'event':
        _event = value;
      case 'data':
        _data.add(value);
    }
    return null;
  }
}
