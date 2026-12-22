import Foundation
import Observation

/// The connection to one Mac while the app is in the foreground: finds it, holds its event stream, and moves both to a
/// better address when the network changes.
@MainActor @Observable
final class MacLink {
    enum State: Equatable {
        case off
        /// Finding the Mac, or finding it again.
        case looking
        case connected(Route.Way)
        case unreachable(Unreachable)
        /// This app is too old for the Mac, or the Mac for this app.
        case oldApp(String), oldMac(String)
        /// The Mac no longer knows this phone.
        case unpaired
    }

    /// Where the Mac may be. Kept up to date from what the Mac says of itself.
    struct Addresses: Equatable, Codable, Sendable {
        var local: URL?
        var away: URL?
    }

    private(set) var state = State.off {
        didSet {
            if case .connected = oldValue, !isConnected { onLost() }
            switch state {
            case let .unreachable(why): lastReason = why
            case .looking: break
            default: lastReason = nil
            }
        }
    }
    /// Why the last search failed. It stays while the next one is on, so what's said of the Mac doesn't come and go.
    private(set) var lastReason: Unreachable?
    var isConnected: Bool { if case .connected = state { true } else { false } }
    @ObservationIgnored var addresses: Addresses
    /// The last event that came, to carry on from.
    @ObservationIgnored private(set) var lastEvent: String?
    @ObservationIgnored var onEvent: (MacEvent) -> Void = { _ in }
    @ObservationIgnored var onAddresses: (Addresses) -> Void = { _ in }
    /// There was a connection until now.
    @ObservationIgnored var onLost: () -> Void = {}

    @ObservationIgnored private let client: MacClient
    @ObservationIgnored private let cert: String?
    @ObservationIgnored private let surroundings: any Surroundings
    @ObservationIgnored private let pace: Pace

    @ObservationIgnored private var onLocalNetwork = true
    /// The address the stream is on.
    @ObservationIgnored private var route: Route?
    @ObservationIgnored private var network: Task<Void, Never>?
    /// Works towards a stream until there is one.
    @ObservationIgnored private var connecting: Task<Void, Never>?
    /// The search `connecting` is on, for an action that needs an address meanwhile.
    @ObservationIgnored private var finding: Task<Reach.Found, Never>?
    @ObservationIgnored private var stream: Task<Void, Never>?
    /// While on Tailscale: waits for the local network to have the Mac again.
    @ObservationIgnored private var homecoming: Task<Void, Never>?
    /// The stream is on its way to a better address.
    @ObservationIgnored private var moving = false
    @ObservationIgnored private var failures = 0
    /// Nothing says what was missed when the last stream ended before its first numbered event.
    @ObservationIgnored private var missed = false
    /// There was a stream before this one.
    @ObservationIgnored private var met = false

    init(client: MacClient, cert: String?, addresses: Addresses, surroundings: any Surroundings, pace: Pace = Pace()) {
        self.client = client
        self.cert = cert
        self.addresses = addresses
        self.surroundings = surroundings
        self.pace = pace
    }

    // MARK: - Foreground and background

    func start() {
        guard network == nil else { return }
        networkChanged()
        network = Task { [weak self, surroundings] in
            var first = true
            for await local in surroundings.changes() {
                guard let self, !Task.isCancelled else { return }
                let changed = !first || local != onLocalNetwork
                first = false
                onLocalNetwork = local
                // What the first one tells is the network the app opened on, where the search already started.
                if changed { networkChanged() }
            }
        }
    }

    func stop() {
        end()
        state = .off
    }

    private func end() {
        for task in [network, connecting, stream, homecoming] { task?.cancel() }
        finding?.cancel()
        (network, connecting, stream, homecoming, finding, route) = (nil, nil, nil, nil, nil, nil)
        moving = false
    }

    /// Tries at once instead of waiting for the next try.
    func tryNow() {
        guard network != nil, stream == nil else { return }
        networkChanged()
    }

    private func networkChanged() {
        failures = 0
        // The old address may never answer from here, so nothing new goes to it.
        route = nil
        connect()
    }

    // MARK: - The stream

    /// Starts over from the first way in. A stream that's still open stays until the new one is.
    private func connect(after wait: Duration? = nil) {
        connecting?.cancel()
        finding?.cancel()
        finding = nil
        homecoming?.cancel()
        moving = false
        if stream == nil, wait == nil { state = .looking }
        connecting = Task { [weak self] in
            var wait = wait
            while true {
                if let wait { try? await Task.sleep(for: wait) }
                guard !Task.isCancelled, let self else { return }
                let next = await attempt()
                guard !Task.isCancelled else { return }
                guard let next else {
                    connecting = nil
                    return
                }
                wait = next
            }
        }
    }

    /// Nil once the stream is open; else how long to wait before the next try.
    private func attempt() async -> Duration? {
        let found = await search().value
        guard !Task.isCancelled else { return nil }
        switch found {
        case let .unreachable(why):
            if stream == nil { state = .unreachable(why) }
            return retry()
        case let .route(found):
            switch await open(found) {
            case .open: return nil
            case let .failed(wait):
                if route == found { route = nil }
                return wait ?? retry()
            }
        }
    }

    private func retry() -> Duration {
        defer { failures += 1 }
        return pace.retries[min(failures, pace.retries.count - 1)]
    }

    private enum Opened {
        case open
        /// `wait` is how long the Mac asked to be left alone.
        case failed(wait: Duration?)
    }

    /// Opens the stream at an address, where the last one left off, and drops the last one.
    private func open(_ route: Route) async -> Opened {
        var call = Call(target: Target.path("phone", "events"), timeout: pace.silence)
        call.headers["Accept"] = "text/event-stream"
        call.headers["Last-Event-ID"] = lastEvent
        do {
            let answer = try await client.open(call, at: route.url)
            guard !Task.isCancelled else { return .failed(wait: nil) }
            let old = stream
            missed = met && call.headers["Last-Event-ID"] == nil
            met = true
            stream = follow(answer)
            old?.cancel()
            self.route = route
            moving = false
            state = .connected(route.way)
            watchForHome()
            return .open
        } catch {
            guard !Task.isCancelled, case let .mac(.refused(refusal)) = error else { return .failed(wait: nil) }
            settle(refusal)
            return .failed(wait: refusal.wait)
        }
    }

    private func follow(_ answer: OpenAnswer) -> Task<Void, Never> {
        Task { [weak self] in
            var lines = EventLines()
            do {
                for try await piece in answer.bytes {
                    for raw in lines.read(piece) {
                        guard !Task.isCancelled, let self else { return }
                        take(raw)
                    }
                }
            } catch {}
            guard !Task.isCancelled, let self else { return }
            streamEnded()
        }
    }

    private func take(_ raw: RawEvent) {
        if let id = raw.id { lastEvent = id }
        // One that can't be read is skipped like one this app doesn't know, so it can't stop the ones after it.
        guard let event = (try? MacEvent(raw)) ?? nil else { return }
        switch event {
        case let .hello(mac):
            failures = 0
            learn(mac)
        case let .mac(mac): learn(mac)
        case .removed:
            end()
            state = .unpaired
        default: break
        }
        onEvent(event)
        if case .hello = event, missed {
            missed = false
            onEvent(.reset)
        }
    }

    private func streamEnded() {
        stream = nil
        route = nil
        state = .looking
        // While moving, `homecoming` is what opens the new one.
        if !moving { homecoming?.cancel() }
        // The Mac closes the old stream when this phone opens a new one.
        if connecting == nil, !moving { connect(after: retry()) }
    }

    /// Saves where the Mac says it is. A Mac with no local address now keeps the last one: it may be back there.
    private func learn(_ mac: Mac) {
        var new = addresses
        if let local = mac.localUrl.flatMap({ Address.local($0) }) { new.local = local }
        new.away = mac.awayUrl.flatMap { Address.away($0) }
        remember(new)
    }

    private func remember(_ new: Addresses) {
        guard new != addresses else { return }
        addresses = new
        onAddresses(new)
    }

    /// Stops for the refusals that trying again can't change.
    private func settle(_ refusal: Refusal) {
        switch refusal.code {
        case .unpaired:
            guard state != .unpaired else { return }
            end()
            state = .unpaired
            // Told the same way as when the Mac removes this phone while it's connected.
            onEvent(.removed)
        case .oldApp:
            end()
            state = .oldApp(refusal.text)
        case .oldMac:
            end()
            state = .oldMac(refusal.text)
        default: break
        }
    }

    // MARK: - Finding the Mac

    private func search() -> Task<Reach.Found, Never> {
        if let finding { return finding }
        let reach = Reach(
            mac: client.mac, cert: cert, local: addresses.local, away: addresses.away, onLocalNetwork: onLocalNetwork,
            surroundings: surroundings, pace: pace, answers: answers
        )
        let search = Task { [weak self] in
            let found = await reach.find()
            if !Task.isCancelled, let self {
                finding = nil
                if case let .route(route) = found {
                    self.route = route
                    keep(route)
                }
            }
            return found
        }
        finding = search
        return search
    }

    /// Saves an address found over Bonjour, now that the Mac answered there.
    private func keep(_ route: Route) {
        guard route.way == .bonjour else { return }
        var new = addresses
        new.local = route.url
        remember(new)
    }

    /// Any answer signed for by the right Mac will do, a refusal too: the stream finds out what's wrong.
    private var answers: @Sendable (URL) async -> Bool {
        let call = Call(target: Read<Mac>.mac.target, timeout: pace.answer)
        return { [client] address in
            do throws(MacClient.Failure) {
                _ = try await client.send(call, to: address)
                return true
            } catch {
                return if case .mac(.refused) = error { true } else { false }
            }
        }
    }

    private func watchForHome() {
        homecoming?.cancel()
        homecoming = nil
        guard route?.way == .away, let cert else { return }
        let looks = surroundings.look(for: client.mac, cert: cert)
        homecoming = Task { [weak self, answers] in
            for await look in looks {
                guard case let .found(url) = look, await answers(url), !Task.isCancelled, let self else { continue }
                let home = Route(way: .bonjour, url: url)
                keep(home)
                moving = true
                let opened = await open(home)
                guard !Task.isCancelled else { return }
                moving = false
                if case .failed = opened, stream == nil { return connect(after: retry()) }
            }
        }
    }

    // MARK: - Asking

    /// Sends to the address the stream is on. When that doesn't connect, nothing was sent, so the Mac is looked for once
    /// more. Nothing is kept to send later.
    func send(_ call: Call, face: FaceCheck? = nil) async throws(MacError) -> Answer {
        var tries = 0
        while true {
            let address = try await address()
            tries += 1
            do {
                return try await client.send(call, to: address, face: face)
            } catch {
                switch error {
                case .notSent where tries == 1: if route?.url == address { route = nil }
                case .notSent:
                    throw .unreachable(Reach.reason(
                        onLocalNetwork: onLocalNetwork, isNear: addresses.local.map(surroundings.isNear) ?? true, hasAway: addresses.away != nil,
                        permission: true
                    ))
                case let .mac(error):
                    if case let .refused(refusal) = error { settle(refusal) }
                    throw error
                }
            }
        }
    }

    private func address() async throws(MacError) -> URL {
        while true {
            if let route { return route.url }
            // Without the stream, nothing says which network the phone is on.
            if network == nil { for await local in surroundings.changes() { onLocalNetwork = local; break } }
            let search = search()
            let found = await search.value
            if Task.isCancelled { throw .cancelled }
            // The network changed meanwhile, and another search is on.
            if search.isCancelled { continue }
            switch found {
            case let .route(route): return route.url
            case let .unreachable(why): throw .unreachable(why)
            }
        }
    }

    func read<Value>(_ read: Read<Value>) async throws(MacError) -> Value { try read.value(try await send(read.call).body) }

    func perform<Value>(_ action: Action<Value>, face: FaceCheck? = nil) async throws(MacError) -> Value {
        try action.value(try await send(action.call, face: face).body)
    }
}

extension Read {
    var call: Call { Call(target: target) }
}
