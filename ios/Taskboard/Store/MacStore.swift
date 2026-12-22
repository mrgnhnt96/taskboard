import Foundation
import Observation

/// Everything the app knows of one Mac: how it's connected, what's shown of it, and what was last shown.
@MainActor @Observable
final class MacStore: Identifiable {
    enum State: Equatable {
        case link(MacLink.State)
        /// The Mac removed this phone, or its keys are gone.
        case pairAgain
    }

    private(set) var record: SavedMac
    /// What the Mac last said of itself, for its card.
    private(set) var mac: Mac?
    private var link: MacLink?

    @ObservationIgnored let saved: SavedCopy
    /// Has the attached file that's shown now.
    @ObservationIgnored let opened: Files
    @ObservationIgnored let pace: Pace
    @ObservationIgnored private let world: World
    @ObservationIgnored private let changed: () -> Void
    @ObservationIgnored private var shown: [Weak] = []

    private struct Weak { weak var it: (any Shown)? }

    nonisolated let id: String
    var name: String { mac?.name ?? record.name }
    var state: State { record.removed ? .pairAgain : .link(link?.state ?? .off) }
    /// Why it can't be reached, also while it's being tried again.
    var lastReason: Unreachable? { link?.lastReason }
    var isConnected: Bool { link?.isConnected ?? false }

    /// `changed` is told when the record should be written again.
    init(_ record: SavedMac, world: World, changed: @escaping () -> Void = {}) {
        id = record.id
        self.record = record
        self.world = world
        self.changed = changed
        opened = world.opened
        pace = world.pace
        saved = SavedCopy(mac: record.id, files: world.copies)
        mac = saved.read(Read<Mac>.mac.target).flatMap { try? Read<Mac>.mac.value($0) }
    }

    // MARK: - Foreground and background

    func foreground() {
        // Keys that can't be read now, as while the phone is locked, are tried again next time.
        try? connection().start()
    }

    /// Made when it's first needed. An answer from a notification uses it without opening the stream.
    private func connection() throws(MacError) -> MacLink {
        guard !record.removed else { throw .pairAgain }
        if let link { return link }
        let found: KeyPair?
        do { found = try world.keys.load(for: id) } catch { throw .locked }
        guard let keys = found else {
            removed()
            throw .pairAgain
        }
        let client = MacClient(mac: id, phone: record.phone.id, keys: keys, wire: world.wire(record.cert))
        let link = MacLink(client: client, cert: record.cert, addresses: record.addresses, surroundings: world.surroundings, pace: pace)
        link.onEvent = { [weak self] in self?.take($0) }
        link.onAddresses = { [weak self] addresses in
            self?.record.addresses = addresses
            self?.changed()
        }
        link.onLost = { [weak self] in self?.heard() }
        self.link = link
        return link
    }

    func background() {
        link?.stop()
        shown.forEach { $0.it?.save() }
        saved.prune()
    }

    func tryNow() { link?.tryNow() }

    private func removed() {
        link?.stop()
        link = nil
        world.keys.forget(id)
        saved.clear()
        mac = nil
        record.removed = true
        changed()
    }

    // MARK: - Asking

    func send(_ call: Call, face: FaceCheck? = nil) async throws(MacError) -> Answer {
        try await connection().send(call, face: face)
    }

    func read<Value>(_ read: Read<Value>) async throws(MacError) -> Value { try read.value(try await send(read.call).body) }

    /// Does it now or fails. It's never kept to send later; after `lost`, the same action can be performed again.
    func perform<Value>(_ action: Action<Value>, face: FaceCheck? = nil) async throws(MacError) -> Value {
        try action.value(try await send(action.call, face: face).body)
    }

    /// Asks the Mac how it is, for when there's no stream to say so.
    func look() async { if let mac = try? await read(.mac) { learn(mac) } }

    // MARK: - Events

    /// Shown for as long as something else holds on to it.
    func show(_ it: any Shown) {
        shown.removeAll { $0.it == nil }
        shown.append(Weak(it: it))
        // Not before its maker is done with it.
        Task { [weak it] in it?.connected() }
    }

    private func take(_ event: MacEvent) {
        switch event {
        case let .hello(mac), let .mac(mac): learn(mac)
        case .removed: return removed()
        case .reset: saved.clear()
        default: break
        }
        for one in shown { one.it?.take(event) }
        if case .hello = event { for one in shown { one.it?.connected() } }
    }

    private func heard() {
        record.heard = .now
        changed()
    }

    private func learn(_ mac: Mac) {
        self.mac = mac
        record.heard = .now
        if let body = try? JSONEncoder.phone.encode(mac) { saved.write(body, for: Read<Mac>.mac.target) }
        record.name = mac.name
        changed()
    }
}

/// What the app stands on: the network, the keys and the files. The stand-in Mac and the tests bring their own.
struct World: Sendable {
    var keys: any KeyStore = Keys.store
    var surroundings: any Surroundings = PhoneSurroundings()
    var wire: @Sendable (_ cert: String?) -> any Wire = { URLSessionWire(pin: $0) }
    var records = Files.records
    var copies = Files.copies
    var opened = Files.opened
    var pace = Pace()
}
