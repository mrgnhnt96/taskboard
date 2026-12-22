import CryptoKit
import Foundation
import Testing
@testable import Taskboard

/// Waits for something the app does by itself.
@MainActor
func eventually(_ what: Comment? = nil, within limit: Duration = .seconds(10), at place: SourceLocation = #_sourceLocation, _ holds: () -> Bool) async throws {
    let deadline = ContinuousClock.now + limit
    while !holds() {
        try #require(ContinuousClock.now < deadline, what ?? "It never happened", sourceLocation: place)
        try await Task.sleep(for: .milliseconds(5))
    }
}

extension Pace {
    static let quick = Pace(
        localFirst: .milliseconds(50), look: .milliseconds(300), answer: 1, retries: [.milliseconds(20), .milliseconds(40)],
        pairing: .milliseconds(600), reread: .milliseconds(10)
    )
}

/// A JSON value without its nulls: leaving a field out says the same.
func plain(_ value: Any) -> NSObject {
    if let fields = value as? [String: Any] { return fields.filter { !($0.value is NSNull) }.mapValues(plain) as NSDictionary }
    if let items = value as? [Any] { return items.map(plain) as NSArray }
    return value as! NSObject
}

func plain(_ data: Data) throws -> NSObject { plain(try JSONSerialization.jsonObject(with: data, options: .fragmentsAllowed)) }

extension StandInMac {
    func asked(_ method: String, _ path: String) -> [Asked] {
        asked.filter { $0.method == method && $0.target.prefix { $0 != "?" } == Target.base + path }
    }

    var streams: [Asked] { asked("GET", "/phone/events") }

    /// Says an event again as the fixtures have it, changed.
    func say<Row: Encodable>(_ event: String, _ field: String, _ row: Row) throws {
        say(event, "{\"\(field)\":\(String(decoding: try JSONEncoder.phone.encode(row), as: UTF8.self))}")
    }
}

/// One Mac with a phone connected to it.
@MainActor
struct Setup {
    let mac: StandInMac
    let around: StandInSurroundings
    let world: World
    let macs: Macs
    var store: MacStore { macs.all[0] }

    init(_ mac: StandInMac = StandInMac(), around: StandInSurroundings = StandInSurroundings(), addresses: MacLink.Addresses? = nil) throws {
        self.mac = mac
        self.around = around
        world = .standIn([mac], surroundings: around, pace: .quick)
        macs = Macs(world: world)
        var record = mac.record
        if let addresses { record.addresses = addresses }
        try macs.add(record, keys: StandInKeys.pair)
    }

    func connect() async throws {
        macs.foreground()
        try await eventually("It never connected") { store.isConnected && store.mac != nil }
    }
}
