import Foundation
import Observation

/// One list out of the same list on each Mac that's shown.
@MainActor @Observable
final class Together<Item: Row> {
    struct Placed: Identifiable {
        let mac: MacStore
        let item: Item
        /// Two Macs have the same refs.
        var id: String { "\(mac.id) \(item.id)" }
    }

    private var lists: [(mac: MacStore, list: Listing<Item>)] = []
    @ObservationIgnored private let make: (MacStore) -> Listing<Item>
    @ObservationIgnored private let comesFirst: (Item, Item) -> Bool
    /// Told what a Mac lists, each time it was read.
    @ObservationIgnored var didRead: (MacStore, [Item]) -> Void = { _, _ in }

    /// `comesFirst` is each Mac's own order, so a page that comes later joins at the end.
    init(_ make: @escaping (MacStore) -> Listing<Item>, comesFirst: @escaping (Item, Item) -> Bool) {
        self.make = make
        self.comesFirst = comesFirst
    }

    /// Keeps the lists of the Macs that are still shown.
    func follow(_ macs: [MacStore]) {
        lists = macs.map { mac in
            if let old = lists.first(where: { $0.mac === mac }) { return old }
            let list = make(mac)
            list.didRead = { [weak self, weak mac] rows in if let mac { self?.didRead(mac, rows) } }
            return (mac, list)
        }
    }

    /// Each Mac's rows stay in the order it gave them; `comesFirst` only settles whose is next.
    var rows: [Placed] {
        var rest = lists.map { one in one.list.rows.map { Placed(mac: one.mac, item: $0) }[...] }, all: [Placed] = []
        while let next = rest.indices.filter({ !rest[$0].isEmpty }).min(by: { comesFirst(rest[$0].first!.item, rest[$1].first!.item) }) {
            all.append(rest[next].removeFirst())
        }
        return all
    }

    var total: Int { lists.reduce(0) { $0 + $1.list.total } }
    /// A first read is on its way.
    var isLoading: Bool { lists.contains { !$0.list.isLoaded && !$0.list.isUnreadable && !$0.mac.isGone } }
    /// The Macs whose list came in a way this app can't read, or not at all.
    var unreadable: [MacStore] { lists.filter { $0.list.isUnreadable && !$0.mac.isGone }.map(\.mac) }
    /// A Mac that can't be reached never said what it has, so nothing can be said of it.
    var isUnknown: Bool { lists.contains { !$0.list.isLoaded } }
    var hasMore: Bool { lists.contains { $0.list.hasMore && $0.mac.isConnected } }

    func more() async {
        for one in lists where one.list.hasMore && one.mac.isConnected { await one.list.more() }
    }

    func refresh() async {
        for one in lists where one.mac.isConnected { await one.list.refresh() }
    }
}
