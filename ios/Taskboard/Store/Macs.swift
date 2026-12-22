import Foundation
import Observation

/// The Macs this phone is connected to, side by side. Each has its own keys, connection and content, so nothing one of
/// them says can touch another's.
@MainActor @Observable
final class Macs {
    private(set) var all: [MacStore] = []
    @ObservationIgnored let world: World
    @ObservationIgnored private var inForeground = false

    private static let file = "macs.json"

    init(world: World = World()) {
        self.world = world
        let records = world.records.read(Self.file).flatMap { try? JSONDecoder.phone.decode([SavedMac].self, from: $0) }
        all = (records ?? []).map(store)
    }

    subscript(id: String) -> MacStore? { all.first { $0.id == id } }

    /// Opens a stream to every Mac.
    func foreground() {
        inForeground = true
        all.forEach { $0.foreground() }
    }

    /// Closes the streams. What waits on the owner then comes as notifications.
    func background() {
        inForeground = false
        all.forEach { $0.background() }
    }

    /// Keeps a Mac that was just paired. One that was here before starts over with its new keys.
    @discardableResult
    func add(_ record: SavedMac, keys: KeyPair) throws -> MacStore {
        try world.keys.keep(keys, for: record.id)
        let new = store(record)
        if let place = all.firstIndex(where: { $0.id == record.id }) {
            all[place].background()
            all[place] = new
        } else {
            all.append(new)
        }
        write()
        if inForeground { new.foreground() }
        return new
    }

    /// Drops everything this phone has of a Mac. Tell the Mac first with `Action.leave`, when it can be reached.
    func forget(_ id: String) {
        guard let place = all.firstIndex(where: { $0.id == id }) else { return }
        let store = all.remove(at: place)
        store.background()
        store.saved.clear()
        world.keys.forget(id)
        write()
    }

    private func store(_ record: SavedMac) -> MacStore {
        MacStore(record, world: world) { [weak self] in self?.write() }
    }

    private func write() {
        guard let data = try? JSONEncoder.phone.encode(all.map(\.record)) else { return }
        world.records.write(data, as: Self.file)
    }
}
