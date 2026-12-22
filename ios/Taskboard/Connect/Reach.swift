import Foundation

/// How a Mac is reached now.
struct Route: Equatable, Sendable {
    enum Way: String, Sendable {
        case saved = "local_url", bonjour, away = "away_url"
    }

    var way: Way
    var url: URL
}

/// How long the app waits for things. Tests are quicker.
struct Pace: Sendable {
    /// How long the local network has before Tailscale is tried too.
    var localFirst: Duration = .seconds(2)
    /// How long a look over Bonjour goes on when nothing is found.
    var look: Duration = .seconds(6)
    /// How long an address may take to answer.
    var answer: TimeInterval = 8
    /// After losing the stream: the wait before each try, the last one repeated.
    var retries: [Duration] = [.seconds(1), .seconds(2), .seconds(4), .seconds(8), .seconds(16), .seconds(30)]
    /// The stream says something every 20 seconds. After this much silence it's lost.
    var silence: TimeInterval = 45
    /// How long pairing keeps trying to connect, the owner's answer to iOS's network question included.
    var pairing: Duration = .seconds(30)
    /// The least time between two reads of the same page.
    var reread: Duration = .seconds(1)
}

/// Finds a way to a Mac: the saved local address and Bonjour at once, and Tailscale once those had their chance.
struct Reach: Sendable {
    var mac: String
    var cert: String?
    var local: URL?
    var away: URL?
    var onLocalNetwork: Bool
    var surroundings: any Surroundings
    var pace: Pace
    /// Whether the Mac answers at an address. On the local network that includes its certificate.
    var answers: @Sendable (URL) async -> Bool

    enum Found: Equatable, Sendable {
        case route(Route)
        case unreachable(Unreachable)
    }

    private enum News: Sendable {
        case saved(Route?), bonjour(Route?), denied, waited, away(Route?)
    }

    func find() async -> Found {
        await withTaskGroup(of: News.self) { group in
            var localTries = 0, denied = false, awayAsked = false
            func askAway() {
                guard let away, !awayAsked else { return }
                awayAsked = true
                group.addTask { .away(await answers(away) ? Route(way: .away, url: away) : nil) }
            }

            if let local {
                localTries += 1
                group.addTask { .saved(await answers(local) ? Route(way: .saved, url: local) : nil) }
            }
            if let cert {
                localTries += 1
                group.addTask { await look(cert) }
            }
            if away != nil {
                group.addTask {
                    try? await Task.sleep(for: pace.localFirst)
                    return .waited
                }
            }
            if localTries == 0 { askAway() }

            // The first to answer wins, even a local address that took longer than Tailscale was held back for.
            var awayLeft = away != nil
            while localTries > 0 || awayLeft, let news = await group.next() {
                switch news {
                case let .saved(route?), let .bonjour(route?), let .away(route?):
                    group.cancelAll()
                    return .route(route)
                case .saved, .bonjour: localTries -= 1
                case .denied:
                    localTries -= 1
                    denied = true
                case .waited: askAway()
                case .away: awayLeft = false
                }
                if localTries == 0 { askAway() }
            }
            group.cancelAll()
            return .unreachable(Self.reason(
                onLocalNetwork: onLocalNetwork, isNear: local.map(surroundings.isNear) ?? true, hasAway: away != nil, permission: !denied
            ))
        }
    }

    private func look(_ cert: String) async -> News {
        await withTaskGroup(of: News.self) { group in
            group.addTask {
                for await look in surroundings.look(for: mac, cert: cert) {
                    switch look {
                    case .denied: return .denied
                    case let .found(url): if await answers(url) { return .bonjour(Route(way: .bonjour, url: url)) }
                    }
                }
                return .bonjour(nil)
            }
            group.addTask {
                // Off a local network there's nobody to hear from, except over this phone's own hotspot.
                try? await Task.sleep(for: onLocalNetwork ? pace.look : pace.localFirst)
                return .bonjour(nil)
            }
            defer { group.cancelAll() }
            return await group.next() ?? .bonjour(nil)
        }
    }

    /// `isNear` is whether the phone is on the network the Mac was last seen on.
    static func reason(onLocalNetwork: Bool, isNear: Bool, hasAway: Bool, permission: Bool) -> Unreachable {
        if !onLocalNetwork, !hasAway { return .away }
        if !permission { return .noPermission }
        if hasAway { return .noAnswer }
        return isNear ? .notFound : .away
    }
}
