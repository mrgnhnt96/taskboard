import CryptoKit
import Foundation
import Testing
@testable import Taskboard

@MainActor
struct PairingTests {
    static let file = Fixtures.object("pairing")
    static let code = "tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE"

    // MARK: - The link and what's signed

    @Test func links() throws {
        for one in Self.file["links"] as! [[String: Any]] {
            let text = Fixtures.text(one, "link"), link = try PairLink(text, debug: true)
            #expect(link.mac == Fixtures.text(one, "mac") && link.name == Fixtures.text(one, "name"))
            #expect(link.url.absoluteString == Fixtures.text(one, "url") && link.code == Fixtures.text(one, "code"))
            #expect(link.cert == one["cert"] as? String)
            #expect(((try? PairLink(text, debug: false)) != nil) == (one["release_app"] as! Bool), "\(text)")
        }
        for one in Self.file["refused_links"] as! [[String: Any]] {
            let why = Fixtures.text(one, "why")
            #expect(throws: why == "a newer kind of link" ? PairLink.Problem.newer : .refused, "\(why)") {
                try PairLink(Fixtures.text(one, "link"), debug: true)
            }
        }
        for text in ["https://example.com", "", "taskboard-pair://v1?mac=mac_1&name=A", Self.link(mac: "../../etc")] {
            #expect(throws: PairLink.Problem.notALink) { try PairLink(text) }
        }
    }

    @Test func requestAndCheckNumber() throws {
        let request = Self.file["request"] as! [String: Any], body = Data(Fixtures.text(request, "body").utf8)
        let headers = request["headers"] as! [String: String]
        let signer = Signer(mac: StandInMac.id, phone: Signer.pairing, keys: StandInKeys.pair)
        let stamp = Signer.Stamp(time: Int64(headers["X-Phone-Time"]!)!, nonce: headers["X-Phone-Nonce"]!)
        for (face, lines) in [(false, "lines"), (true, "face_lines")] {
            let made = signer.lines(method: "POST", target: Fixtures.text(request, "target"), body: body, stamp: stamp, face: face)
            #expect(made == Fixtures.text(request, lines))
        }
        let keys = StandInKeys.pair
        #expect(CheckNumber.make(code: Self.code, request: keys.request.publicKey, face: keys.face.publicKey) == Fixtures.text(Self.file, "check"))
    }

    // MARK: - Pairing

    private static func link(mac: String = StandInMac.id) -> String {
        "taskboard-pair://v1?mac=\(mac)&name=Studio&url=https%3A%2F%2F192.168.1.20%3A8443&cert=\(StandInMac().cert)&code=\(code)"
    }

    private func session(_ mac: StandInMac, around: StandInSurroundings = StandInSurroundings()) throws -> (PairSession, Task<Void, Never>) {
        let session = PairSession(
            try PairLink(Self.link()), phoneName: "Alex's iPhone", model: "iPhone18,1", keyStore: StandInKeys(), wire: mac, surroundings: around,
            pace: .quick
        )
        return (session, Task { await session.run() })
    }

    private func waiting() -> StandInMac {
        let mac = StandInMac()
        mac.set { $0.code = Self.code }
        return mac
    }

    @Test func confirmed() async throws {
        let mac = waiting(), (session, run) = try session(mac)
        try await eventually { mac.isAskedToPair && session.step != .connecting }
        guard case let .confirm(check, until) = session.step else { return #expect(Bool(false), "\(session.step)") }
        #expect(check == Fixtures.text(Self.file, "check") && until > .now)
        #expect(session.made == nil)

        // The body is what the fixtures have.
        let request = Self.file["request"] as! [String: Any]
        let sent = try #require(mac.asked.first)
        #expect(sent.target == Fixtures.text(request, "target") && sent.headers["X-Phone-Id"] == "pair" && sent.face)
        let known = try plain(Data(Fixtures.text(request, "body").utf8)) as! [String: Any], body = try plain(sent.body!) as! [String: Any]
        #expect(Set(body.keys) == Set(known.keys) && body["name"] as? String == "Alex's iPhone")
        #expect((body["request_key"] as! [String: String])["type"] == "software", "The simulator says so")
        #expect((body["request_key"] as! [String: String])["public"] == (known["request_key"] as! [String: String])["public"])
        #expect((body["face_key"] as! [String: String])["public"] == (known["face_key"] as! [String: String])["public"])

        mac.decide()
        await run.value
        guard case .paired = session.step else { return #expect(Bool(false), "\(session.step)") }
        let made = try #require(session.made)
        #expect(made.saved == mac.record)

        // What came of it connects.
        let macs = Macs(world: .standIn([mac], pace: .quick))
        macs.foreground()
        try macs.add(made.saved, keys: made.keys)
        try await eventually { macs.all.first?.isConnected == true }
    }

    @Test func turnedDown() async throws {
        for (code, problem) in [("declined", PairSession.Problem.declined("No.")), ("expired", .expired("No."))] {
            let mac = waiting(), (session, run) = try session(mac)
            try await eventually { mac.isAskedToPair }
            mac.decide((code, "No."))
            await run.value
            #expect(session.step == .failed(problem) && session.made == nil)
        }
    }

    @Test func wrongCode() async throws {
        let mac = waiting()
        mac.set { $0.code = "another" }
        let (session, run) = try session(mac)
        await run.value
        #expect(session.step == .failed(.refused(.badCode, "That code has expired. Show a new one on the Mac.")))
    }

    /// Something in between showed the Mac other keys than this phone's.
    @Test func otherDigits() async throws {
        let mac = waiting()
        mac.set { $0.check = "123456" }
        let (session, run) = try session(mac)
        await run.value
        #expect(session.step == .failed(.checkDiffers) && session.made == nil)
    }

    @Test func droppedWhileWaiting() async throws {
        let mac = waiting(), (session, run) = try session(mac)
        try await eventually { mac.isAskedToPair && session.step != .connecting }
        mac.dropPairing()
        try await eventually { mac.isAskedToPair }
        mac.decide()
        await run.value
        guard case .paired = session.step else { return #expect(Bool(false), "\(session.step)") }
        #expect(mac.asked.count == 2 && mac.asked[0].body == mac.asked[1].body)
    }

    @Test func overBonjourAndNotAtAll() async throws {
        let new = URL(string: "https://192.168.1.77:8443")!, mac = waiting()
        mac.set { $0.answersAt = [new] }
        let (session, run) = try session(mac, around: StandInSurroundings(look: [mac.id: .found(new)]))
        try await eventually { mac.isAskedToPair }
        mac.decide()
        await run.value
        #expect(session.made != nil)

        for (look, why) in [(nil, Unreachable.notFound), (.denied, .noPermission)] as [(Look?, Unreachable)] {
            let around = StandInSurroundings(look: look.map { [mac.id: $0] } ?? [:])
            let (lost, run) = try self.session(StandInMac(answersAt: []), around: around)
            await run.value
            #expect(lost.step == .failed(.unreachable(why)))
        }
    }
}
