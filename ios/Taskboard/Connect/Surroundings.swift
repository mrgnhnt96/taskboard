import Foundation
import Network

enum Look: Equatable, Sendable {
    case found(URL)
    /// iOS doesn't let the app look on the local network.
    case denied
}

/// The network around the phone. Tests and previews have one of their own.
protocol Surroundings: Sendable {
    /// Whether the phone is on a local network: now, and again each time the network changes.
    func changes() -> AsyncStream<Bool>
    /// Looks for one Mac over Bonjour until the stream is dropped. The first look makes iOS ask for permission.
    func look(for mac: String, cert: String) -> AsyncStream<Look>
    /// Whether an address is on a network the phone is on. True when there's no telling.
    func isNear(_ address: URL) -> Bool
}

enum Bonjour {
    static let service = "_taskboard._tcp"

    /// Whether a service says it's this Mac with this certificate. Its name isn't trusted, and neither is this until the
    /// certificate it shows has been checked.
    static func matches(_ record: [String: String], mac: String, cert: String) -> Bool {
        record["v"] == "1" && record["mac"] == mac && record["cert"] == cert
    }

    static func url(_ host: NWEndpoint.Host, _ port: NWEndpoint.Port) -> URL? {
        let text = "\(host)".prefix { $0 != "%" }
        return Address.local(text.contains(":") ? "https://[\(text)]:\(port)" : "https://\(text):\(port)")
    }
}

struct PhoneSurroundings: Surroundings {
    func changes() -> AsyncStream<Bool> {
        AsyncStream { more in
            let monitor = NWPathMonitor()
            nonisolated(unsafe) var last: [String]?
            monitor.pathUpdateHandler = { path in
                let now = ["\(path.status)"] + path.availableInterfaces.map(\.name) + path.gateways.map { "\($0)" }
                guard now != last else { return }
                last = now
                more.yield(path.availableInterfaces.contains { $0.type == .wifi || $0.type == .wiredEthernet })
            }
            more.onTermination = { _ in monitor.cancel() }
            monitor.start(queue: DispatchQueue(label: "network-changes"))
        }
    }

    func look(for mac: String, cert: String) -> AsyncStream<Look> {
        AsyncStream { more in
            let search = BonjourSearch(mac: mac, cert: cert) { more.yield($0) }
            more.onTermination = { _ in search.stop() }
            search.start()
        }
    }

    func isNear(_ address: URL) -> Bool { Subnet.areAnyNear(address, Subnet.current()) }
}

/// An IPv4 network the phone is on.
struct Subnet: Equatable, Sendable {
    var address: UInt32
    var mask: UInt32

    static func areAnyNear(_ url: URL, _ subnets: [Subnet]) -> Bool {
        // The other kinds of address come from a network's router, and change without the phone going anywhere.
        guard let host = url.host(), let ip = IPv4Address(host), !subnets.isEmpty else { return true }
        let wanted = ip.rawValue.reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        return subnets.contains { wanted & $0.mask == $0.address & $0.mask }
    }

    static func current() -> [Subnet] {
        var first: UnsafeMutablePointer<ifaddrs>?
        guard getifaddrs(&first) == 0 else { return [] }
        defer { freeifaddrs(first) }
        return sequence(first: first, next: { $0?.pointee.ifa_next }).compactMap { one in
            guard let one = one?.pointee, let address = ip(one.ifa_addr), let mask = ip(one.ifa_netmask) else { return nil }
            // A VPN's or the carrier's addresses say nothing about where the phone is.
            let name = String(cString: one.ifa_name)
            return ["en", "bridge", "lo"].contains { name.hasPrefix($0) } ? Subnet(address: address, mask: mask) : nil
        }
    }

    private static func ip(_ address: UnsafeMutablePointer<sockaddr>?) -> UInt32? {
        guard let address, address.pointee.sa_family == UInt8(AF_INET) else { return nil }
        return address.withMemoryRebound(to: sockaddr_in.self, capacity: 1) { UInt32(bigEndian: $0.pointee.sin_addr.s_addr) }
    }
}

/// Everything here happens on `queue`.
private final class BonjourSearch: @unchecked Sendable {
    private let mac: String
    private let cert: String
    private let tell: @Sendable (Look) -> Void
    private let queue = DispatchQueue(label: "bonjour")
    private let browser = NWBrowser(for: .bonjourWithTXTRecord(type: Bonjour.service, domain: "local."), using: .tcp)
    private var resolving: [NWEndpoint: [NWConnection]] = [:]

    init(mac: String, cert: String, tell: @escaping @Sendable (Look) -> Void) {
        self.mac = mac
        self.cert = cert
        self.tell = tell
    }

    func start() {
        browser.stateUpdateHandler = { [weak self] state in
            switch state {
            case let .waiting(error), let .failed(error):
                if case .dns(DNSServiceErrorType(kDNSServiceErr_PolicyDenied)) = error { self?.tell(.denied) }
            default: break
            }
        }
        browser.browseResultsChangedHandler = { [weak self] results, _ in self?.sort(results) }
        browser.start(queue: queue)
    }

    func stop() {
        queue.async { [self] in
            browser.cancel()
            resolving.values.joined().forEach { $0.cancel() }
            resolving = [:]
        }
    }

    private func sort(_ results: Set<NWBrowser.Result>) {
        let ours = results.filter { result in
            guard case let .bonjour(record) = result.metadata else { return false }
            return Bonjour.matches(record.dictionary, mac: mac, cert: cert)
        }
        let endpoints = Set(ours.map(\.endpoint))
        for (endpoint, connections) in resolving where !endpoints.contains(endpoint) {
            connections.forEach { $0.cancel() }
            resolving[endpoint] = nil
        }
        for endpoint in endpoints where resolving[endpoint] == nil {
            resolving[endpoint] = [.v4, .v6].map { resolve(endpoint, $0) }
        }
    }

    /// The network framework only gives a service's address once it's connected to it.
    private func resolve(_ endpoint: NWEndpoint, _ version: NWProtocolIP.Options.Version) -> NWConnection {
        let settings = NWParameters.tcp
        (settings.defaultProtocolStack.internetProtocol as? NWProtocolIP.Options)?.version = version
        let connection = NWConnection(to: endpoint, using: settings)
        connection.stateUpdateHandler = { [weak self, weak connection] state in
            guard case .ready = state, let connection else { return }
            if case let .hostPort(host, port) = connection.currentPath?.remoteEndpoint, let url = Bonjour.url(host, port) {
                self?.tell(.found(url))
            }
            connection.cancel()
        }
        connection.start(queue: queue)
        return connection
    }
}
