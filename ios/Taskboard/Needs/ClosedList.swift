import Foundation
import Observation

/// The to-dos the owner closed today without doing them, from every shown Mac that can reopen them.
@MainActor @Observable
final class ClosedList {
    /// One of them, and opening it again.
    @MainActor @Observable
    final class Entry: @MainActor Identifiable {
        let mac: MacStore
        let item: ClosedTodo
        let deed = Deed()
        fileprivate(set) var isOpen = false

        init(_ mac: MacStore, _ item: ClosedTodo) {
            self.mac = mac
            self.item = item
        }

        var id: String { "\(mac.id) \(item.id)" }
        fileprivate var isBusy: Bool { deed.doing != nil || deed.failure != nil }

        /// `then` is told once it waits on the owner again.
        func reopen(then: @escaping @MainActor () -> Void = {}) async {
            await deed.ask(.reopen, .reopen(item.ref), of: mac) { [weak self] error in
                // It was opened somewhere else.
                guard case let .refused(refusal) = error, refusal.code == .conflict else { return false }
                self?.isOpen = true
                return true
            } then: { [weak self] _ in
                self?.isOpen = true
                Haptic.press.play()
                then()
            }
        }
    }

    let list = Together<ClosedTodo>({ $0.closed() }) { $0.at > $1.at }
    /// Those whose closing was undone, which their Mac may not have listed yet.
    private var undone: [Entry] = []
    @ObservationIgnored private var entries: [String: Entry] = [:]

    func follow(_ macs: [MacStore]) { list.follow(macs.filter(\.canReopen)) }
    func refresh() async { await list.refresh() }

    var rows: [Entry] {
        let listed = list.rows.filter { Self.isToday($0.item.at, on: $0.mac) }.map { entry($0.mac, $0.item) }.filter { !$0.isOpen }
        return undone.filter { one in one.deed.failure != nil && !listed.contains { $0.id == one.id } } + listed
    }

    /// Opens what was just closed.
    func undo(_ item: ClosedTodo, on mac: MacStore) async {
        let listed = list.rows.first { $0.mac === mac && $0.item.ref == item.ref }?.item, entry = entry(mac, listed ?? item)
        undone.removeAll { $0.id == entry.id }
        undone.append(entry)
        await entry.reopen()
    }

    private func entry(_ mac: MacStore, _ item: ClosedTodo) -> Entry {
        let id = "\(mac.id) \(item.id)"
        if let old = entries[id], old.mac === mac, old.item == item || old.isBusy { return old }
        let entry = Entry(mac, item)
        entries[id] = entry
        return entry
    }

    /// A day is over at the Mac's own midnight.
    private static func isToday(_ date: Date, on mac: MacStore) -> Bool {
        var calendar = Calendar.current
        if let zone = mac.mac.flatMap({ TimeZone(identifier: $0.tz) }) { calendar.timeZone = zone }
        return calendar.isDateInToday(date)
    }
}

extension MacStore {
    /// Whether it lists what was closed today, and opens it again.
    var canReopen: Bool { mac?.features.contains("closed") == true }
}
