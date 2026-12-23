import CryptoKit
import Foundation
import Testing
@testable import Runner

/// Against the fixtures the Mac's own tests use.
struct SigningTests {
    struct Case: Decodable, CustomTestStringConvertible, Sendable {
        struct Signed: Decodable { var mac, phone, method, target, body, nonce, key, faceKey: String? }
        var name, method, target, lines: String
        var body, faceLines: String?
        var headers: [String: String]
        var status: Int
        var signed: Signed?
        var testDescription: String { name }

        /// Header names keep their case; everything else is snake case.
        static let all: [Case] = {
            struct File: Decodable { var cases: [Case] }
            return try! JSONDecoder.phone.decode(File.self, from: Contract.data("signing")).cases
        }()

        var signer: Signer {
            Signer(mac: signed?.mac ?? SigningTests.file["mac"] as! String, phone: signed?.phone ?? headers["X-Phone-Id"]!, keys: SigningTests.pair)
        }
        var stamp: Signer.Stamp { .init(time: Int64(headers["X-Phone-Time"]!)!, nonce: signed?.nonce ?? headers["X-Phone-Nonce"]!) }
        var signedBody: Data? { (signed?.body ?? body).map { Data($0.utf8) } }

        func lines(face: Bool) -> String {
            signer.lines(method: signed?.method ?? method, target: signed?.target ?? target, body: signedBody, stamp: stamp, face: face)
        }
    }

    private static var file: [String: Any] { Contract.object("signing") }
    private static func key(_ name: String, _ half: String) -> Data {
        Data(base64url: (file["keys"] as! [String: [String: String]])[name]![half]!)!
    }
    private static var pair: KeyPair {
        func key(_ name: String) -> SoftwareKey {
            SoftwareKey(key: try! .init(rawRepresentation: Self.key(name, "private")), asksForFace: false)
        }
        return KeyPair(request: key("request"), face: key("face"))
    }

    private func holds(_ signature: String?, _ key: String, _ lines: String) throws -> Bool {
        let raw = try #require(signature.flatMap { Data(base64url: $0) })
        return try P256.Signing.PublicKey(x963Representation: Self.key(key, "public"))
            .isValidSignature(.init(rawRepresentation: raw), for: Data(lines.utf8))
    }

    @Test(arguments: Case.all)
    func linesAndSignatures(_ one: Case) throws {
        #expect(one.lines(face: false) == one.lines)
        #expect(try holds(one.headers["X-Phone-Signature"], one.signed?.key ?? "request", one.lines))
        if let faceLines = one.faceLines {
            #expect(one.lines(face: true) == faceLines)
            #expect(try holds(one.headers["X-Phone-Face-Signature"], one.signed?.faceKey ?? "face", faceLines))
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
        #expect(try holds(headers["X-Phone-Signature"], "request", one.lines))
        if let lines = one.faceLines { #expect(try holds(headers["X-Phone-Face-Signature"], "face", lines)) }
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
