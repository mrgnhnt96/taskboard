import CryptoKit
import Foundation
import Network
import Security
import Synchronization
import Testing
@testable import Runner

/// A small HTTPS server on this machine.
final class Server: Sendable {
    enum Reply: Sendable {
        case answer(String), hangUp, nothing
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
