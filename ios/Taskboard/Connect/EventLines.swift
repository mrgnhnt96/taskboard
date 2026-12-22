import Foundation

/// One event as it came: its id if it has one, its kind and its line of JSON.
struct RawEvent: Equatable, Sendable {
    var id: String?
    var event: String
    var data: String
}

/// Reads `text/event-stream` a piece at a time, wherever the pieces are cut.
struct EventLines {
    private var line = Data()
    private var id: String?
    private var event: String?
    private var data: [String] = []

    mutating func read(_ piece: Data) -> [RawEvent] {
        var events: [RawEvent] = []
        for byte in piece {
            if byte == UInt8(ascii: "\n") {
                if line.last == UInt8(ascii: "\r") { line.removeLast() }
                if let event = end(String(decoding: line, as: UTF8.self)) { events.append(event) }
                line.removeAll(keepingCapacity: true)
            } else {
                line.append(byte)
            }
        }
        return events
    }

    private mutating func end(_ line: String) -> RawEvent? {
        guard !line.isEmpty else {
            defer { (id, event, data) = (nil, nil, []) }
            return data.isEmpty ? nil : RawEvent(id: id, event: event ?? "message", data: data.joined(separator: "\n"))
        }
        let parts = line.split(separator: ":", maxSplits: 1, omittingEmptySubsequences: false)
        guard parts.count == 2, !parts[0].isEmpty else { return nil }
        let value = String(parts[1].first == " " ? parts[1].dropFirst() : parts[1])
        switch parts[0] {
        case "id": id = value
        case "event": event = value
        case "data": data.append(value)
        default: break
        }
        return nil
    }
}
