import CryptoKit
import Foundation
import Network
import Security
import Synchronization
import Testing
@testable import Taskboard

/// The real connection, against a server with a certificate it made itself, as the Mac's is.
struct WireTests {
    private let request = { (server: Server) in URLRequest(url: server.url.appending(target: "/tasks/api/phone/mac")!, timeoutInterval: 5) }

    @Test func thePinnedCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nX-Taskboard-Mac: mac_1\r\nContent-Length: 2\r\n\r\n{}") }
        let answer = try await URLSessionWire(pin: server.pin).send(request(server))
        #expect(answer.status == 200 && answer.header("x-taskboard-mac") == "mac_1" && answer.body == Data("{}".utf8))
    }

    /// Another certificate, however good its name and dates: nothing is sent to that server.
    @Test func anotherCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n") }
        for pin in [Pin.fingerprint(Data("another".utf8)), nil] {
            await #expect(throws: WireError.notSent) { try await URLSessionWire(pin: pin).send(request(server)) }
            await #expect(throws: WireError.notSent) { _ = try await URLSessionWire(pin: pin).open(request(server)) }
        }
        #expect(server.heard.isEmpty)
    }

    @Test func nobodyThere() async throws {
        let server = try await Server { _ in .hangUp }
        let request = request(server), wire = URLSessionWire(pin: server.pin)
        server.stop()
        try await Task.sleep(for: .milliseconds(100))
        await #expect(throws: WireError.notSent) { try await wire.send(request) }
    }

    /// The request got there and the answer didn't: it may have been done, and it isn't sent twice.
    @Test func hungUpOn() async throws {
        let server = try await Server { _ in .hangUp }
        var post = request(server)
        post.httpMethod = "POST"
        post.httpBody = Data("{}".utf8)
        await #expect(throws: WireError.lost) { try await URLSessionWire(pin: server.pin).send(post) }
        #expect(server.heard.count == 1)
    }

    @Test func noAnswer() async throws {
        let server = try await Server { _ in .nothing }
        var request = request(server)
        request.timeoutInterval = 0.5
        await #expect(throws: WireError.lost) { try await URLSessionWire(pin: server.pin).send(request) }
    }

    @Test func cancelled() async throws {
        let server = try await Server { _ in .nothing }
        let request = request(server), wire = URLSessionWire(pin: server.pin)
        let asking = Task { () -> WireError? in
            do throws(WireError) { _ = try await wire.send(request) } catch { return error }
            return nil
        }
        while server.heard.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        asking.cancel()
        #expect(await asking.value == .cancelled)
    }

    @Test func noRedirects() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 307 Temporary Redirect\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n") }
        #expect(try await URLSessionWire(pin: server.pin).send(request(server)).status == 307)
        #expect(server.heard.count == 1)
    }

    @Test func aStreamAsItComes() async throws {
        let server = try await Server { _ in .start("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\nevent: hello\ndata: {}\n\n") }
        let open = try await URLSessionWire(pin: server.pin).open(request(server))
        #expect(open.head.status == 200)
        var lines = EventLines(), got: [RawEvent] = []
        for try await piece in open.bytes {
            got += lines.read(piece)
            if got.count == 1 { server.say("id: 1\nevent: task\ndata: {}\n\n") }
            if got.count == 2 { break }
        }
        #expect(got.map(\.event) == ["hello", "task"])
    }

    @Test func aSilentStreamIsLost() async throws {
        let server = try await Server { _ in .start("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\n\r\n: hi\n") }
        var request = request(server)
        request.timeoutInterval = 1
        let open = try await URLSessionWire(pin: server.pin).open(request), began = ContinuousClock.now
        await #expect(throws: (any Error).self) { for try await _ in open.bytes {} }
        #expect(ContinuousClock.now - began < .seconds(4))
    }

    @Test func aRefusedStream() async throws {
        let body = #"{"error":"No.","code":"unpaired"}"#
        let server = try await Server { _ in .answer("HTTP/1.1 401 Unauthorized\r\nContent-Length: \(body.count)\r\n\r\n\(body)") }
        let open = try await URLSessionWire(pin: server.pin).open(request(server))
        #expect(open.head.status == 401 && Refusal(open.head).code == .unpaired)
    }
}

/// A small HTTPS server on this machine.
private final class Server: Sendable {
    enum Reply: Sendable {
        case answer(String), start(String), hangUp, nothing
    }

    let pin: String
    private let listener: NWListener
    private let queue = DispatchQueue(label: "test-server")
    private let state = Mutex<(heard: [String], open: [NWConnection])>(([], []))

    var url: URL { URL(string: "https://127.0.0.1:\(listener.port!.rawValue)")! }
    var heard: [String] { state.withLock { $0.heard } }

    init(_ reply: @escaping @Sendable (String) -> Reply) async throws {
        let made = try Self.identity()
        pin = made.pin
        let tls = NWProtocolTLS.Options()
        sec_protocol_options_set_local_identity(tls.securityProtocolOptions, made.identity)
        listener = try NWListener(using: NWParameters(tls: tls))
        listener.newConnectionHandler = { [weak self] connection in self?.serve(connection, reply) }
        await withCheckedContinuation { (ready: CheckedContinuation<Void, Never>) in
            listener.stateUpdateHandler = { if case .ready = $0 { ready.resume() } }
            listener.start(queue: queue)
        }
    }

    deinit { stop() }

    func stop() {
        listener.cancel()
        state.withLock { $0.open.forEach { $0.cancel() } }
    }

    func say(_ text: String) {
        state.withLock { $0.open.last }?.send(content: Data(text.utf8), completion: .contentProcessed { _ in })
    }

    private func serve(_ connection: NWConnection, _ reply: @escaping @Sendable (String) -> Reply) {
        connection.start(queue: queue)
        connection.receive(minimumIncompleteLength: 1, maximumLength: 65_536) { [weak self] data, _, _, _ in
            guard let self, let data, !data.isEmpty else { return connection.cancel() }
            let text = String(decoding: data, as: UTF8.self)
            state.withLock {
                $0.heard.append(text)
                $0.open.append(connection)
            }
            switch reply(text) {
            case let .answer(text): connection.send(content: Data(text.utf8), isComplete: true, completion: .contentProcessed { _ in })
            case let .start(text): connection.send(content: Data(text.utf8), completion: .contentProcessed { _ in })
            case .hangUp: connection.cancel()
            case .nothing: break
            }
        }
    }

    // MARK: - Its certificate, made anew each time so no key is kept anywhere

    private static func identity() throws -> (identity: sec_identity_t, pin: String) {
        let key = P256.Signing.PrivateKey()
        func item(_ tag: UInt8, _ parts: [UInt8]...) -> [UInt8] {
            let inside = parts.flatMap { $0 }, count = inside.count
            return [tag] + (count < 128 ? [UInt8(count)] : count < 256 ? [0x81, UInt8(count)] : [0x82, UInt8(count >> 8), UInt8(count & 255)]) + inside
        }
        let ecdsaSha256 = item(0x30, item(0x06, [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02]))
        let name = item(0x30, item(0x31, item(0x30, item(0x06, [0x55, 0x04, 0x03]), item(0x0c, Array("Test Mac".utf8)))))
        let dates = item(0x30, item(0x17, Array("260101000000Z".utf8)), item(0x17, Array("460101000000Z".utf8)))
        let inside = item(
            0x30, item(0xa0, item(0x02, [2])), item(0x02, [1]), ecdsaSha256, name, dates, name, Array(key.publicKey.derRepresentation)
        )
        let signature = try key.signature(for: Data(inside)).derRepresentation
        let der = Data(item(0x30, inside, ecdsaSha256, item(0x03, [0], Array(signature))))

        let settings = [kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom, kSecAttrKeyClass: kSecAttrKeyClassPrivate] as CFDictionary
        let secret = try #require(SecKeyCreateWithData(key.x963Representation as CFData, settings, nil))
        let cert = try #require(SecCertificateCreateWithData(nil, der as CFData))
        let identity = try #require(SecIdentityCreate(nil, cert, secret))
        return (try #require(sec_identity_create(identity)), Pin.fingerprint(der))
    }
}
