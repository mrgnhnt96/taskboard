import CryptoKit
import Foundation
import Synchronization
import Testing
@testable import Runner

/// One request from Swift to a Mac, without Flutter.
struct MacSenderTests {
    private let call = Call(method: "POST", target: "/tasks/api/tasks/17/answer", body: Data(#"{"text":"Cart"}"#.utf8))

    /// The real connection, to a server with a certificate it made itself, as the Mac's is.
    @Test func reachesTheMacWithThePinnedCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nX-Taskboard-Mac: mac_1\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}") }
        let mac = SavedMac.sample(cert: server.pin, local: server.url)
        let sender = MacSender(macs: { [mac] }, keys: SomeKeys(), surroundings: StillSurroundings(), pace: .quick)
        #expect(try await sender.send(call, to: sender.mac("mac_1")) == Data("{}".utf8))
        let sent = try #require(server.heard.last)
        #expect(sent.hasPrefix("POST /tasks/api/tasks/17/answer HTTP/1.1"))
        #expect(sent.localizedCaseInsensitiveContains("X-Phone-Id: p1") && sent.localizedCaseInsensitiveContains("X-Phone-Signature: "))
    }

    /// Nothing at all is said to a server with another certificate.
    @Test func anotherCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nX-Taskboard-Mac: mac_1\r\nConnection: close\r\nContent-Length: 2\r\n\r\n{}") }
        let mac = SavedMac.sample(cert: Pin.fingerprint(Data("another".utf8)), local: server.url)
        let sender = MacSender(macs: { [mac] }, keys: SomeKeys(), surroundings: StillSurroundings(), pace: .quick)
        await #expect(throws: MacError.unreachable(.notFound)) { _ = try await sender.send(call, to: mac) }
        #expect(server.heard.isEmpty)
    }

    /// Signed with the phone's request key, over what's really sent.
    @Test func theSignatureIsTheRequestKeys() async throws {
        let keys = SomeKeys(), mac = SavedMac.sample(), wire = StandInWire()
        _ = try await MacSender(wire: wire, macs: [mac], keys: keys).send(call, to: mac)
        let sent = try #require(wire.posts.last)
        #expect(sent.value(forHTTPHeaderField: "X-Phone-Api") == "1" && sent.value(forHTTPHeaderField: "X-Taskboard-Mac") == nil)
        #expect(sent.httpBody == call.body)
        #expect(sent.value(forHTTPHeaderField: "X-Phone-Signature")?.isEmpty == false)
    }

    @Test func overTailscaleWhenTheLocalNetworkDoesNotAnswer() async throws {
        let mac = SavedMac.sample(away: URL(string: "https://studio.tail1234.ts.net")), wire = StandInWire()
        wire.answers { request throws(WireError) in
            guard request.url?.host() == "studio.tail1234.ts.net" else { throw .notSent }
            return .fine
        }
        _ = try await MacSender(wire: wire, macs: [mac]).send(call, to: mac)
        #expect(wire.posts.count == 1)
    }

    /// The Mac may have done it, so the very same request is sent once more, and no more than that.
    @Test func aLostConnection() async throws {
        let mac = SavedMac.sample(), wire = StandInWire()
        wire.answers { [wire] request throws(WireError) in
            if request.httpMethod == "POST", wire.posts.count == 1 { throw .lost }
            return .fine
        }
        _ = try await MacSender(wire: wire, macs: [mac]).send(call, to: mac)
        #expect(wire.posts.map(\.httpBody) == [call.body, call.body])

        let silent = StandInWire()
        silent.answers { request throws(WireError) in
            if request.httpMethod == "POST" { throw .lost }
            return .fine
        }
        await #expect(throws: MacError.lost) { _ = try await MacSender(wire: silent, macs: [mac]).send(call, to: mac) }
        #expect(silent.posts.count == 2)
    }

    /// It's never said that an answer didn't arrive when it may have.
    @Test func lostAndThenGone() async throws {
        let mac = SavedMac.sample(), wire = StandInWire()
        wire.answers { [wire] request throws(WireError) in
            guard request.httpMethod == "POST" else { if wire.posts.isEmpty { return .fine } else { throw .notSent } }
            throw wire.posts.count == 1 ? .lost : .notSent
        }
        await #expect(throws: MacError.lost) { _ = try await MacSender(wire: wire, macs: [mac]).send(call, to: mac) }
    }

    @Test func noOneToSendItTo() async throws {
        struct Locked: Error {}
        var sender = MacSender(wire: StandInWire(), macs: [.sample(removed: true)])
        #expect(throws: MacError.pairAgain) { try sender.mac("mac_1") }
        #expect(throws: MacError.pairAgain) { try sender.mac("mac_2") }
        sender.macs = { throw Locked() }
        #expect(throws: MacError.locked) { try sender.mac("mac_1") }
        sender.keys = SomeKeys(isThere: false)
        await #expect(throws: MacError.pairAgain) { _ = try await sender.send(call, to: .sample()) }
    }
}

// MARK: - What it works with

extension Pace {
    static let quick = Pace(localFirst: .milliseconds(50), look: .milliseconds(300), answer: 1)
}

extension SavedMac {
    static func sample(
        id: String = "mac_1", cert: String? = "pin", local: URL? = URL(string: "https://192.168.1.20:7529"), away: URL? = nil, removed: Bool = false
    ) -> SavedMac {
        SavedMac(
            id: id, name: "Mac Studio", phone: .init(id: "p1", name: "iPhone"), cert: cert, addresses: .init(local: local, away: away),
            removed: removed, heard: nil
        )
    }
}

extension MacSender {
    init(wire: StandInWire, macs: [SavedMac], keys: SomeKeys = SomeKeys()) {
        self.init(macs: { macs }, keys: keys, surroundings: StillSurroundings(), pace: .quick, wire: { _ in wire })
    }
}

/// The same two keys for every Mac.
struct SomeKeys: KeyStore {
    var isThere = true
    private let pair = try! SoftwareKeys().make()

    init(isThere: Bool = true) { self.isThere = isThere }
    func make() throws -> KeyPair { pair }
    func load(for _: String) throws -> KeyPair? { isThere ? pair : nil }
}

/// A local network with nobody on Bonjour.
struct StillSurroundings: Surroundings {
    func changes() -> AsyncStream<Bool> { AsyncStream { $0.yield(true) } }
    func look(for _: String, cert _: String) -> AsyncStream<Look> { AsyncStream { $0.finish() } }
    func isNear(_: URL) -> Bool { true }
}

extension Answer {
    static let fine = json("{}")
    static func json(_ text: String, status: Int = 200) -> Answer {
        Answer(status: status, headers: ["X-Taskboard-Mac": "mac_1"], body: Data(text.utf8))
    }
}

final class StandInWire: Wire {
    typealias Answers = @Sendable (URLRequest) async throws(WireError) -> Answer
    private let state = Mutex<(heard: [URLRequest], answers: Answers)>(([], { _ throws(WireError) in .fine }))

    var heard: [URLRequest] { state.withLock { $0.heard } }
    var posts: [URLRequest] { heard.filter { $0.httpMethod == "POST" } }
    func answers(_ answers: @escaping Answers) { state.withLock { $0.answers = answers } }

    func send(_ request: URLRequest) async throws(WireError) -> Answer {
        let answers = state.withLock {
            $0.heard.append(request)
            return $0.answers
        }
        return try await answers(request)
    }

    func open(_: URLRequest) async throws(WireError) -> OpenAnswer { throw .notSent }
}
