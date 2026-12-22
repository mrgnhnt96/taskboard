import CryptoKit
import Foundation
import Testing
@testable import Taskboard

/// Against the fixtures the Mac's own tests use.
struct SigningTests {
    struct Case: Decodable, CustomTestStringConvertible, Sendable {
        struct Signed: Decodable { var mac, phone, method, target, body, nonce, key, faceKey: String? }
        var name, method, target, lines, bodySha256: String
        var body, faceLines, keyType: String?
        var headers: [String: String]
        var status: Int
        var macMinApi, macApi: Int?
        var code: String?
        var signed: Signed?
        var testDescription: String { name }

        /// Header names keep their case; everything else is snake case.
        static let all: [Case] = {
            struct File: Decodable { var cases: [Case] }
            return try! JSONDecoder.phone.decode(File.self, from: Fixtures.data("signing")).cases
        }()

        var signer: Signer {
            Signer(mac: signed?.mac ?? StandInMac.id, phone: signed?.phone ?? headers["X-Phone-Id"]!, keys: StandInKeys.pair)
        }
        var stamp: Signer.Stamp { .init(time: Int64(headers["X-Phone-Time"]!)!, nonce: signed?.nonce ?? headers["X-Phone-Nonce"]!) }
        var signedBody: Data? { (signed?.body ?? body).map { Data($0.utf8) } }

        func lines(face: Bool = false) -> String {
            signer.lines(method: signed?.method ?? method, target: signed?.target ?? target, body: signedBody, stamp: stamp, face: face)
        }

        var request: URLRequest {
            var request = URLRequest(url: StandInMac.local.appending(target: target)!)
            request.httpMethod = method
            request.httpBody = body.map { Data($0.utf8) }
            headers.forEach { request.setValue($1, forHTTPHeaderField: $0) }
            return request
        }
    }

    private static func key(_ name: String) throws -> P256.Signing.PublicKey {
        let keys = Fixtures.object("signing")["keys"] as! [String: [String: String]]
        return try .init(x963Representation: Data(base64url: keys[name]!["public"]!)!)
    }

    private func holds(_ signature: String?, _ key: P256.Signing.PublicKey, _ lines: String) throws -> Bool {
        let raw = try #require(signature.flatMap { Data(base64url: $0) })
        return key.isValidSignature(try .init(rawRepresentation: raw), for: Data(lines.utf8))
    }

    @Test(arguments: Case.all)
    func linesAndSignatures(_ one: Case) throws {
        #expect(one.lines() == one.lines(face: false))
        #expect(one.lines() == one.lines)
        #expect(try holds(one.headers["X-Phone-Signature"], Self.key(one.signed?.key ?? "request"), one.lines))
        if let faceLines = one.faceLines {
            #expect(one.lines(face: true) == faceLines)
            #expect(try holds(one.headers["X-Phone-Face-Signature"], Self.key(one.signed?.faceKey ?? "face"), faceLines))
        }
    }

    /// What this app signs is what the Mac checks.
    @Test(arguments: Case.all.filter { $0.status == 200 })
    func ownHeaders(_ one: Case) throws {
        let headers = try one.signer.headers(
            method: one.method, target: one.target, body: one.signedBody, stamp: one.stamp, face: one.faceLines == nil ? nil : FaceCheck("")
        )
        #expect(Set(headers.keys) == Set(one.headers.keys))
        for name in ["X-Phone-Api", "X-Phone-Id", "X-Phone-Time", "X-Phone-Nonce"] { #expect(headers[name] == one.headers[name]) }
        #expect(try holds(headers["X-Phone-Signature"], Self.key("request"), one.lines))
        if let lines = one.faceLines { #expect(try holds(headers["X-Phone-Face-Signature"], Self.key("face"), lines)) }
    }

    /// The stand-in Mac lets through and refuses what the real one does.
    @Test(arguments: Case.all)
    func standInAgrees(_ one: Case) async throws {
        let mac = StandInMac()
        mac.set {
            $0.now = 1_790_000_000_000
            $0.takesSoftwareKeys = one.code != "software_key"
            $0.speaks = (one.macMinApi ?? Signer.api)...(one.macApi ?? Signer.api)
        }
        if one.code == "replayed" { #expect(try await mac.send(one.request).status == 200) }
        let answer = try await mac.send(one.request)
        #expect(answer.status == one.status)
        if let code = one.code { #expect(Refusal(answer).code == Refusal.Code(rawValue: code)) }
    }

    @Test func stampsDiffer() {
        let one = Signer.Stamp.now(), other = Signer.Stamp.now(ahead: 300_000)
        #expect(one.nonce != other.nonce)
        #expect(Data(base64url: one.nonce)?.count == 16)
        #expect((299_000...301_000).contains(other.time - one.time))
    }

    @Test func simulatorKeysSayTheyAreSoftware() throws {
        let store = SoftwareKeys(), mac = "mac_keychain_test"
        defer { store.forget(mac) }
        #expect(Keys.store is SoftwareKeys)
        let made = try store.make()
        #expect(made.request.type == .software && made.face.type == .software)
        #expect(made.request.publicKey != made.face.publicKey)
        #expect(try store.load(for: mac) == nil)
        try store.keep(made, for: mac)
        let kept = try #require(try store.load(for: mac))
        #expect(kept.request.publicKey == made.request.publicKey && kept.face.publicKey == made.face.publicKey)
        store.forget(mac)
        #expect(try store.load(for: mac) == nil)
    }

    @Test func base64url() {
        #expect(Data([0xfb, 0xff]).base64url == "-_8")
        #expect(Data(base64url: "-_8") == Data([0xfb, 0xff]))
        for bad in ["-_8=", "+/8", "a b", "a"] { #expect(Data(base64url: bad) == nil) }
    }
}
