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

    /// `comesFirst` is each Mac's own order, so a page that comes later joins at the end.
    init(_ make: @escaping (MacStore) -> Listing<Item>, comesFirst: @escaping (Item, Item) -> Bool) {
        self.make = make
        self.comesFirst = comesFirst
    }

    /// Keeps the lists of the Macs that are still shown.
    func follow(_ macs: [MacStore]) {
        lists = macs.map { mac in lists.first { $0.mac === mac } ?? (mac, make(mac)) }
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
    var isLoading: Bool { lists.contains { !$0.list.isLoaded && !$0.mac.isGone } }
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
