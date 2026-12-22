import Foundation
import Observation

/// What an event means for a list.
enum Change<Item: Row> {
    /// The row as it is now, and whether it belongs in this list.
    case row(Item, belongs: Bool)
    case gone(Item.ID)
    /// It changed in a way only another read can tell.
    case unclear
}

/// A list of rows that fills a page at a time. Events change its rows without another read, except where only the Mac
/// knows a new row's place.
@MainActor @Observable
final class Listing<Item: Row>: Shown {
    private(set) var rows: [Item] = []
    /// How many there are on the Mac, the ones not loaded included.
    private(set) var total = 0
    /// Nil until it was ever read: an empty list isn't the same as one nobody has seen.
    private(set) var isLoaded = false
    private(set) var isLoadingMore = false
    private(set) var trouble: MacError?
    var hasMore: Bool { next != nil }
    /// It was never read, and asking again by itself won't help.
    var isUnreadable: Bool {
        guard !isLoaded else { return false }
        if case .refused(let refusal) = trouble { return refusal.wait == nil }
        return trouble == .unreadable
    }
    /// Told what the Mac lists, each time it was read.
    @ObservationIgnored var didRead: ([Item]) -> Void = { _ in }

    private var next: String?
    @ObservationIgnored private let list: ListRead<Item>
    @ObservationIgnored private let change: (MacEvent) -> Change<Item>?
    /// The list's order, when the rows tell it. Else rows stay where they are, and a new one means another read.
    @ObservationIgnored private let comesFirst: ((Item, Item) -> Bool)?
    @ObservationIgnored private let store: MacStore
    @ObservationIgnored private let reader: Rereader
    /// What arrived while a read was on. The answer may be older, so it's applied again on top.
    @ObservationIgnored private var meanwhile: [Change<Item>] = []
    @ObservationIgnored private var reads = 0

    init(
        _ list: ListRead<Item>, in store: MacStore, comesFirst: ((Item, Item) -> Bool)? = nil,
        change: @escaping (MacEvent) -> Change<Item>?
    ) {
        self.list = list
        self.store = store
        self.comesFirst = comesFirst
        self.change = change
        reader = Rereader(pace: store.pace.reread)
        if let body = store.saved.read(list.page().target), let page = try? list.page().value(body) { fill(page) }
        store.show(self)
    }

    func take(_ event: MacEvent) {
        if event == .reset {
            reader.want()
            return connected()
        }
        guard let change = change(event) else { return }
        if reads > 0 { meanwhile.append(change) }
        let count = rows.count
        apply(change)
        // What's gone must not be back when the app is closed before it saves.
        if rows.count < count { save() }
        connected()
    }

    func connected() {
        guard store.isConnected else { return }
        reader.run { [weak self] in await self?.load() ?? false }
    }

    func refresh() async {
        reader.want()
        store.tryNow()
        connected()
        await reader.finished()
    }

    /// Loads the next page. Call it as the last rows come into view.
    func more() async {
        guard let cursor = next, !isLoadingMore else { return }
        isLoadingMore = true
        defer { isLoadingMore = false }
        guard let page = await fetch(list.page(cursor)) else { return }
        // The list was read afresh meanwhile, and this page may not follow on it.
        guard next == cursor else { return }
        let shown = Set(rows.map(\.id))
        rows += page.items.filter { !shown.contains($0.id) }
        total = page.total
        next = page.next
        caughtUp()
    }

    func save() {
        guard isLoaded, let body = try? JSONEncoder.phone.encode(Paged(items: rows, total: total, next: next)) else { return }
        store.saved.write(body, for: list.page().target)
    }

    private func load() async -> Bool {
        // As many as are shown, so scrolling isn't undone.
        let limit = rows.count > 30 ? min(rows.count, 100) : nil
        guard let page = await fetch(list.page(limit: limit)) else {
            if case .refused(let refusal) = trouble { return refusal.wait == nil }
            return trouble == .unreadable
        }
        fill(page)
        caughtUp()
        save()
        didRead(rows)
        return true
    }

    private func fetch(_ read: Read<Paged<Item>>) async -> Paged<Item>? {
        reads += 1
        defer {
            reads -= 1
            if reads == 0 { meanwhile = [] }
        }
        do throws(MacError) {
            let page = try await store.read(read)
            trouble = nil
            return page
        } catch {
            if error != .cancelled { trouble = error }
            return nil
        }
    }

    private func fill(_ page: Paged<Item>) {
        rows = page.items
        total = page.total
        next = page.next
        isLoaded = true
    }

    private func caughtUp() { meanwhile.forEach(apply) }

    private func apply(_ change: Change<Item>) {
        switch change {
        case let .row(item, belongs: true):
            let place = rows.firstIndex { $0.id == item.id }
            guard let comesFirst else {
                if let place { rows[place] = item } else { reader.want() }
                return
            }
            if let place { rows.remove(at: place) }
            let new = rows.firstIndex { comesFirst(item, $0) } ?? rows.count
            // A new one past the last row that's loaded comes with its page.
            if place != nil || new < rows.count || next == nil { rows.insert(item, at: new) }
            // Without a row for it, only the Mac knows whether it counted already.
            if place == nil { if next == nil { total += 1 } else { reader.want() } }
        case let .row(item, belongs: false): remove(item.id)
        case let .gone(id): remove(id)
        case .unclear: reader.want()
        }
    }

    private func remove(_ id: Item.ID) {
        guard let place = rows.firstIndex(where: { $0.id == id }) else { return }
        rows.remove(at: place)
        total = max(rows.count, total - 1)
    }
}
