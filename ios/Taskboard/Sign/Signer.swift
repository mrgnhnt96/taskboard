import CryptoKit
import Foundation

/// Signs requests to one Mac, as docs/PHONE-API.md's "Signing" says.
struct Signer: Sendable {
    static let api = 1
    /// The phone id a request to pair is signed with.
    static let pairing = "pair"

    let mac: String
    let phone: String
    let keys: KeyPair

    /// What makes each signature different: the time and 16 random bytes.
    struct Stamp: Sendable {
        var time: Int64
        var nonce: String

        /// `ahead` is how far the Mac's clock is ahead of this phone's, in milliseconds.
        static func now(ahead: Int64 = 0) -> Stamp {
            let random = SymmetricKey(size: .bits128).withUnsafeBytes { Data($0) }
            return Stamp(time: Int64(Date.now.timeIntervalSince1970 * 1000) + ahead, nonce: random.base64url)
        }
    }

    /// The signing headers. A `face` that passed adds the Face ID key's signature.
    func headers(method: String, target: String, body: Data?, stamp: Stamp, face: FaceCheck? = nil) throws -> [String: String] {
        let lines = lines(method: method, target: target, body: body, stamp: stamp)
        var headers = [
            "X-Phone-Api": String(Self.api),
            "X-Phone-Id": phone,
            "X-Phone-Time": String(stamp.time),
            "X-Phone-Nonce": stamp.nonce,
            "X-Phone-Signature": try keys.request.sign(Data(lines.utf8), face: nil).base64url,
        ]
        if let face {
            let lines = self.lines(method: method, target: target, body: body, stamp: stamp, face: true)
            headers["X-Phone-Face-Signature"] = try keys.face.sign(Data(lines.utf8), face: face).base64url
        }
        return headers
    }

    /// The eight lines a key signs. `target` is the path and query exactly as sent.
    func lines(method: String, target: String, body: Data?, stamp: Stamp, face: Bool = false) -> String {
        let digest = SHA256.hash(data: body ?? Data()).map { String(format: "%02x", $0) }.joined()
        let first = face ? "taskboard-phone-face-v1" : "taskboard-phone-v1"
        return [first, mac, phone, method, target, digest, String(stamp.time), stamp.nonce].joined(separator: "\n")
    }
}

enum CheckNumber {
    /// The six digits both screens show while pairing.
    static func make(code: String, request: String, face: String) -> String {
        let digest = SHA256.hash(data: Data("taskboard-pair-check-v1\n\(code)\n\(request)\n\(face)".utf8))
        let number = digest.prefix(4).reduce(UInt32(0)) { $0 << 8 | UInt32($1) }
        return String(format: "%06d", number % 1_000_000)
    }
}
