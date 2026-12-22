import Foundation
import Observation

/// The questions Taskboard answered for the owner, from every shown Mac, the newest first.
@MainActor @Observable
final class HandledList {
    /// One of them, and taking its answer back.
    @MainActor @Observable
    final class Entry: @MainActor Identifiable {
        let mac: MacStore
        let item: Handled
        let deed = Deed()
        fileprivate(set) var isPulled = false

        init(_ mac: MacStore, _ item: Handled) {
            self.mac = mac
            self.item = item
        }

        var id: String { "\(mac.id) \(item.id)" }

        func pullBack() async {
            await deed.ask(.pullBack, .pullBack(item.id), of: mac) { [weak self] _ in
                self?.isPulled = true
                Haptic.sent.play()
            }
        }
    }

    private struct Source {
        let mac: MacStore
        let page: Page<Paged<Handled>>
        /// What came after the first page.
        var older: [Handled] = []
        var next: String?
        var hasRead = false
    }

    private var sources: [Source] = []
    @ObservationIgnored private var entries: [String: Entry] = [:]
    private var isLoadingMore = false

    func follow(_ macs: [MacStore]) {
        sources = macs.map { mac in sources.first { $0.mac === mac } ?? Source(mac: mac, page: mac.handled()) }
    }

    var rows: [Entry] {
        var rows: [Entry] = [], seen: Set<String> = []
        for source in sources {
            for item in (source.page.value?.items ?? []) + source.older where seen.insert("\(source.mac.id) \(item.id)").inserted {
                rows.append(entry(source.mac, item))
            }
            // One that was pulled back leaves the Mac's list, but says so here first.
            for entry in entries.values where entry.mac === source.mac && entry.isPulled && seen.insert(entry.id).inserted { rows.append(entry) }
        }
        return rows.sorted { ($0.item.at, $0.id) > ($1.item.at, $1.id) }
    }

    var total: Int { max(sources.reduce(0) { $0 + ($1.page.value?.total ?? 0) }, 0) }
    var isLoading: Bool { sources.contains { $0.page.value == nil && !$0.page.isUnreadable && !$0.mac.isGone } }
    var unreadable: [MacStore] { sources.filter { $0.page.isUnreadable && !$0.mac.isGone }.map(\.mac) }
    var isUnknown: Bool { sources.contains { $0.page.value == nil } }
    var hasMore: Bool { sources.contains { cursor($0) != nil && $0.mac.isConnected } }

    func more() async {
        guard !isLoadingMore else { return }
        isLoadingMore = true
        defer { isLoadingMore = false }
        for source in sources where source.mac.isConnected {
            guard let cursor = cursor(source), let page = try? await source.mac.read(.handled(before: cursor)) else { continue }
            guard let place = sources.firstIndex(where: { $0.mac === source.mac }) else { continue }
            sources[place].older += page.items
            sources[place].next = page.next
            sources[place].hasRead = true
        }
    }

    func refresh() async {
        for source in sources where source.mac.isConnected { await source.page.refresh() }
    }

    private func cursor(_ source: Source) -> String? { source.hasRead ? source.next : source.page.value?.next }

    private func entry(_ mac: MacStore, _ item: Handled) -> Entry {
        let id = "\(mac.id) \(item.id)"
        if let old = entries[id], old.mac === mac, old.item == item || old.isPulled { return old }
        let entry = Entry(mac, item)
        entries[id] = entry
        return entry
    }
}
