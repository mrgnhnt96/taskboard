import CryptoKit
import Foundation
import Security
import Synchronization

struct Answer: Sendable {
    let status: Int
    let headers: [String: String]
    let body: Data

    func header(_ name: String) -> String? {
        headers.first { $0.key.caseInsensitiveCompare(name) == .orderedSame }?.value
    }
}

/// An answer that keeps coming: the event stream.
struct OpenAnswer: Sendable {
    /// What came first. Its body is empty while `bytes` has the rest.
    let head: Answer
    let bytes: AsyncThrowingStream<Data, any Error>
}

/// Carries signed requests to a Mac and its answers back. The stand-in Mac is one too.
protocol Wire: Sendable {
    func send(_ request: URLRequest) async throws(WireError) -> Answer
    func open(_ request: URLRequest) async throws(WireError) -> OpenAnswer
}

enum WireError: Error, Equatable {
    /// The address didn't connect, or a server there isn't the Mac: nothing was sent.
    case notSent
    /// The connection dropped after sending. The Mac may have done it.
    case lost
    case cancelled
}

/// The real thing. On the local network it talks only to a server with the certificate pinned when pairing; on
/// Tailscale iOS's usual checks apply. It never follows a redirect, and keeps no cookies or cache.
final class URLSessionWire: Wire {
    private let pin: String?
    private let session: URLSession

    init(pin: String?) {
        self.pin = pin
        let settings = URLSessionConfiguration.ephemeral
        settings.urlCache = nil
        settings.httpCookieStorage = nil
        settings.httpShouldSetCookies = false
        settings.requestCachePolicy = .reloadIgnoringLocalCacheData
        settings.waitsForConnectivity = false
        settings.tlsMinimumSupportedProtocolVersion = .TLSv13
        // Reads can overlap an action the Mac takes a minute over, and the stream has one of its own.
        settings.httpMaximumConnectionsPerHost = 6
        session = URLSession(configuration: settings)
    }

    deinit { session.finishTasksAndInvalidate() }

    func send(_ request: URLRequest) async throws(WireError) -> Answer {
        let guardian = Guardian(pin: pin)
        do {
            let (body, response) = try await session.data(for: request, delegate: guardian)
            return try Self.answer(response, body: body)
        } catch {
            throw guardian.wireError(error)
        }
    }

    func open(_ request: URLRequest) async throws(WireError) -> OpenAnswer {
        let guardian = Guardian(pin: pin)
        do {
            let (bytes, response) = try await session.bytes(for: request, delegate: guardian)
            let head = try Self.answer(response, body: Data())
            guard head.status == 200 else {
                var body = Data()
                for try await byte in bytes where body.count < 65_536 { body.append(byte) }
                return OpenAnswer(head: Answer(status: head.status, headers: head.headers, body: body), bytes: .init { $0.finish() })
            }
            return OpenAnswer(head: head, bytes: AsyncThrowingStream { more in
                let reading = Task {
                    do {
                        var line = Data()
                        for try await byte in bytes {
                            line.append(byte)
                            if byte == UInt8(ascii: "\n") {
                                more.yield(line)
                                line.removeAll(keepingCapacity: true)
                            }
                        }
                        more.finish()
                    } catch {
                        more.finish(throwing: error)
                    }
                }
                more.onTermination = { _ in
                    reading.cancel()
                    bytes.task.cancel()
                }
            })
        } catch {
            throw guardian.wireError(error)
        }
    }

    private static func answer(_ response: URLResponse, body: Data) throws -> Answer {
        guard let response = response as? HTTPURLResponse else { throw WireError.lost }
        let headers = response.allHeaderFields.reduce(into: [String: String]()) { all, field in
            if let name = field.key as? String, let value = field.value as? String { all[name] = value }
        }
        return Answer(status: response.statusCode, headers: headers, body: body)
    }
}

/// Watches one request: checks the server's certificate, refuses redirects, and notes whether anything was sent.
private final class Guardian: NSObject, URLSessionTaskDelegate {
    private struct Seen {
        var refused = false
        /// Nil until the request's timings came in.
        var sent: Bool?
    }

    private let pin: String?
    private let seen = Mutex(Seen())

    init(pin: String?) { self.pin = pin }

    func urlSession(_: URLSession, task _: URLSessionTask, didReceive challenge: URLAuthenticationChallenge) async
        -> (URLSession.AuthChallengeDisposition, URLCredential?) {
        let space = challenge.protectionSpace
        guard space.authenticationMethod == NSURLAuthenticationMethodServerTrust else { return (.performDefaultHandling, nil) }
        if space.host.lowercased().hasSuffix(".ts.net") { return (.performDefaultHandling, nil) }
        guard let trust = space.serverTrust, Pin.matches(trust, pin) else {
            seen.withLock { $0.refused = true }
            return (.cancelAuthenticationChallenge, nil)
        }
        return (.useCredential, URLCredential(trust: trust))
    }

    func urlSession(_: URLSession, task _: URLSessionTask, willPerformHTTPRedirection _: HTTPURLResponse, newRequest _: URLRequest)
        async -> URLRequest? { nil }

    func urlSession(_: URLSession, task _: URLSessionTask, didFinishCollecting metrics: URLSessionTaskMetrics) {
        seen.withLock { $0.sent = metrics.transactionMetrics.contains { $0.requestStartDate != nil } }
    }

    func wireError(_ error: any Error) -> WireError {
        if let error = error as? WireError { return error }
        let seen = seen.withLock { $0 }
        if seen.refused { return .notSent }
        if error is CancellationError || Task.isCancelled { return .cancelled }
        // Without the timings, only an error that can't come after sending says nothing was sent.
        return seen.sent ?? !Self.beforeSending.contains((error as? URLError)?.code ?? .unknown) ? .lost : .notSent
    }

    private static let beforeSending: Set<URLError.Code> = [
        .cannotConnectToHost, .cannotFindHost, .dnsLookupFailed, .notConnectedToInternet, .dataNotAllowed,
        .internationalRoamingOff, .secureConnectionFailed, .serverCertificateUntrusted, .serverCertificateHasBadDate,
        .serverCertificateHasUnknownRoot, .serverCertificateNotYetValid, .appTransportSecurityRequiresSecureConnection,
    ]
}

enum Pin {
    /// The SHA-256 of a certificate's DER bytes, base64url.
    static func fingerprint(_ der: Data) -> String { Data(SHA256.hash(data: der)).base64url }

    /// Whether the server's own certificate is the pinned one. Its name, dates and issuer don't count.
    static func matches(_ trust: SecTrust, _ pin: String?) -> Bool {
        guard let pin, let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate], let leaf = chain.first else { return false }
        return fingerprint(SecCertificateCopyData(leaf) as Data) == pin
    }
}
