import Foundation
import Observation

/// Notifications from every Mac: allowing them, answering them, opening what they're about, and taking them back.
@MainActor @Observable
final class Notifications {
    /// Nil until iOS has said.
    private(set) var permission: AlertPermission?

    @ObservationIgnored private let frame: Frame
    @ObservationIgnored private let centre: any AlertCentre
    @ObservationIgnored private let settings: UserDefaults
    @ObservationIgnored private let environment: PushEnvironment
    @ObservationIgnored private var token: String?
    @ObservationIgnored private var telling: Set<String> = []
    @ObservationIgnored private var watches: [Watch] = []
    @ObservationIgnored private var following: Task<Void, Never>?
    private var macs: Macs { frame.macs }

    init(_ frame: Frame, centre: any AlertCentre, settings: UserDefaults = .standard, environment: PushEnvironment = .current) {
        self.frame = frame
        self.centre = centre
        self.settings = settings
        self.environment = environment
    }

    /// Follows the Macs from here on.
    func start() {
        guard following == nil else { return }
        struct Seen: Equatable, Sendable {
            var macs: [ObjectIdentifier]
            var needs: Int?
        }
        let macs = macs
        let seen = Observations { @MainActor in Seen(macs: macs.all.map(ObjectIdentifier.init), needs: macs.needs) }
        following = Task { [weak self] in
            for await _ in seen {
                guard let self else { return }
                watch()
                badge()
            }
        }
    }

    // MARK: - Permission and the token

    /// The owner may have changed it in Settings since.
    func check() async {
        permission = await centre.permission()
        if permission == .allowed { centre.register() }
    }

    func turnOn() async {
        await centre.ask()
        await check()
    }

    func took(_ token: Data) {
        self.token = token.map { String(format: "%02x", $0) }.joined()
        for store in macs.all { Task { await tell(store) } }
    }

    /// Gives a Mac the token when it doesn't have this one yet.
    private func tell(_ store: MacStore) async {
        guard let token, store.isConnected else { return }
        // Connecting a Mac again makes this a new phone to it.
        let mark = "\(store.record.phone.id) \(environment.rawValue) \(token)", name = "push-token-\(store.id)"
        guard settings.string(forKey: name) != mark, telling.insert(store.id).inserted else { return }
        defer { telling.remove(store.id) }
        guard (try? await store.perform(.push(token: token, environment))) != nil else { return }
        settings.set(mark, forKey: name)
    }

    // MARK: - Opening and answering

    func open(_ alert: Alert) { frame.open(alert.place) }

    /// Sends an answer given on the lock screen. One that doesn't get there is told of and then forgotten.
    func answer(_ alert: Alert, _ reply: Reply) async {
        macs.unlock()
        let pushed = alert.pushed, store = macs[pushed.mac]
        let (first, tell) = AsyncStream.makeStream(of: MacError?.self)
        let sending = Task { tell.yield(await send(reply, to: pushed, store)) }
        // The Mac may still have done it when the time is up.
        let done = centre.hold {
            sending.cancel()
            tell.yield(.cancelled)
        }
        defer { done() }
        for await trouble in first {
            if let trouble {
                await centre.post(Alert(alert, unsent: reply.words(pushed), to: store?.name, trouble))
            } else {
                await takeBack([pushed.key], of: pushed.mac)
                await refresh(store)
            }
            return
        }
    }

    private func send(_ reply: Reply, to pushed: Pushed, _ store: MacStore?) async -> MacError? {
        guard let store else { return macs.isLocked ? .locked : .pairAgain }
        guard let ref = pushed.ref else { return .unreadable }
        if case let .option(place) = reply, pushed.ask?.picker == true { return await perform(.pick(ref, for: pushed.key, [[place]]), on: store) }
        return await perform(.answer(ref, for: pushed.key, reply.words(pushed)), on: store)
    }

    private func perform<Value>(_ action: Action<Value>, on store: MacStore) async -> MacError? {
        var isAgain = false
        while true {
            do throws(MacError) {
                _ = try await store.perform(action)
                return nil
            } catch {
                // The Mac does the same action once, so asking again only finds out.
                guard error == .lost, !isAgain, !Task.isCancelled else { return error }
                isAgain = true
            }
        }
    }

    // MARK: - Taking back

    /// A background push.
    func pushed(_ taken: TakenBack) async {
        await takeBack(taken.withdraw, of: taken.mac)
        macs.unlock()
        await refresh(macs[taken.mac])
    }

    private func takeBack(_ keys: [String], of mac: String) async {
        let gone = await centre.delivered().filter { $0.pushed.mac == mac && keys.contains($0.pushed.key) }
        if !gone.isEmpty { centre.remove(gone.map(\.id)) }
    }

    /// Takes back what no longer waits. iOS doesn't deliver every background push.
    private func sweep(_ store: MacStore) async {
        // Before the Mac is asked, so one that comes meanwhile stays.
        let shown = await centre.delivered().filter { $0.pushed.mac == store.id && $0.pushed.isInNeeds }
        guard !shown.isEmpty else { return }
        var waiting: Set<String> = [], next: String?
        repeat {
            guard let page = try? await store.read(ListRead<NeedsItem>.needs().page(next)) else { return }
            waiting.formUnion(page.items.map(\.key))
            next = page.next
        } while next != nil
        let gone = shown.filter { !waiting.contains($0.pushed.key) }
        if !gone.isEmpty { centre.remove(gone.map(\.id)) }
    }

    // MARK: - The badge

    private func badge() { if let needs = macs.needs { centre.badge(needs) } }

    /// Nothing says how a Mac is while the app is in the background.
    private func refresh(_ store: MacStore?) async {
        if let store, !store.isConnected { await store.look() }
        badge()
    }

    // MARK: - Each Mac

    private func watch() {
        watches.removeAll { watch in !macs.all.contains { $0 === watch.store } }
        for store in macs.all where !watches.contains(where: { $0.store === store }) {
            let watch = Watch(store, self)
            watches.append(watch)
            store.show(watch)
        }
    }

    private final class Watch: Shown {
        let store: MacStore
        private weak var owner: Notifications?

        init(_ store: MacStore, _ owner: Notifications) {
            self.store = store
            self.owner = owner
        }

        func take(_ event: MacEvent) {
            guard case let .needsGone(key, _) = event else { return }
            Task { [owner, store] in await owner?.takeBack([key], of: store.id) }
        }

        func connected() {
            guard store.isConnected else { return }
            Task { [owner, store] in await owner?.tell(store) }
            Task { [owner, store] in await owner?.sweep(store) }
        }

        func save() {}
    }
}

private extension Reply {
    /// An option is sent as its label.
    func words(_ pushed: Pushed) -> String {
        switch self {
        case let .words(words): words
        case let .option(place): pushed.ask.flatMap { $0.options.indices.contains(place) ? $0.options[place] : nil } ?? "\(place + 1)"
        }
    }
}
