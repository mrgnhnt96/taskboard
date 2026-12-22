import Foundation
import Observation

/// Something shown that the Mac's events keep up to date.
@MainActor protocol Shown: AnyObject {
    func take(_ event: MacEvent)
    /// The stream is open: read what isn't fresh.
    func connected()
    /// Writes what's shown now to the saved copy.
    func save()
}

/// Reads one thing again and again, at most once a second, and never twice at a time.
@MainActor
final class Rereader {
    /// What's shown may be behind the Mac.
    private(set) var stale = true
    private let pace: Duration
    private var task: Task<Void, Never>?
    private var last: ContinuousClock.Instant?

    init(pace: Duration) { self.pace = pace }

    /// Another read is needed, even while one is on: that one may have missed the change.
    func want() { stale = true }

    /// Reads until nothing is stale. `read` tells whether it's worth going on.
    func run(_ read: @escaping @MainActor () async -> Bool) {
        guard stale, task == nil else { return }
        task = Task { [weak self] in
            while let self, stale, !Task.isCancelled {
                if let last { try? await Task.sleep(until: last + pace) }
                guard !Task.isCancelled else { break }
                stale = false
                last = .now
                if !(await read()) {
                    stale = true
                    break
                }
            }
            if !Task.isCancelled { self?.task = nil }
        }
    }

    /// Ends when the read that's on does.
    func finished() async { await task?.value }

    func stop() {
        task?.cancel()
        task = nil
    }
}

/// One thing's own page. It opens with what was last shown, then with what the Mac says now, and is read again when an
/// event names the thing.
@MainActor @Observable
final class Page<Value: Decodable & Sendable>: Shown {
    private(set) var value: Value?
    /// Why the last read failed. What was shown before stays.
    private(set) var trouble: MacError?

    @ObservationIgnored private let read: Read<Value>
    @ObservationIgnored private let isNamed: (MacEvent) -> Bool
    @ObservationIgnored private let store: MacStore
    @ObservationIgnored private let reader: Rereader

    /// It was never read, and asking again by itself won't help.
    var isUnreadable: Bool {
        guard value == nil else { return false }
        if case .refused(let refusal) = trouble { return refusal.wait == nil }
        return trouble == .unreadable
    }

    init(_ read: Read<Value>, in store: MacStore, isNamed: @escaping (MacEvent) -> Bool) {
        self.read = read
        self.store = store
        self.isNamed = isNamed
        reader = Rereader(pace: store.pace.reread)
        value = store.saved.read(read.target).flatMap { try? read.value($0) }
        store.show(self)
    }

    func take(_ event: MacEvent) {
        guard event == .reset || isNamed(event) else { return }
        reader.want()
        connected()
    }

    func connected() {
        guard store.isConnected else { return }
        reader.run { [weak self] in await self?.load() ?? false }
    }

    /// For pulling down to refresh, and Try again.
    func refresh() async {
        reader.want()
        store.tryNow()
        connected()
        await reader.finished()
    }

    func save() {}

    private func load() async -> Bool {
        do throws(MacError) {
            let body = try await store.send(read.call).body
            value = try read.value(body)
            trouble = nil
            store.saved.write(body, for: read.target)
            return true
        } catch {
            guard error != .cancelled else { return false }
            trouble = error
            guard case let .refused(refusal) = error else { return error == .unreadable }
            if refusal.status == 404 {
                value = nil
                store.saved.delete(read.target)
            }
            return refusal.wait == nil
        }
    }
}
