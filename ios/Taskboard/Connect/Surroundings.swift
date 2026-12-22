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
