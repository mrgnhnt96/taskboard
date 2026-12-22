import Foundation

/// What the code on the Mac's screen says.
struct PairLink: Equatable, Sendable {
    let mac: String
    let name: String
    let url: URL
    /// The fingerprint of the Mac's certificate. Nil only for a debug build's plain localhost address.
    let cert: String?
    let code: String

    enum Problem: Error, Equatable {
        /// It isn't one of ours.
        case notALink
        /// It's from a newer Mac: this app needs an update.
        case newer
        /// It leads somewhere this app doesn't connect to.
        case refused
    }

    init(_ text: String, debug: Bool = Address.debugBuild) throws(Problem) {
        guard let parts = URLComponents(string: text), parts.scheme == "taskboard-pair" else { throw .notALink }
        guard parts.host == "v1" else { throw .newer }
        let values = Dictionary((parts.queryItems ?? []).map { ($0.name, $0.value ?? "") }, uniquingKeysWith: { first, _ in first })
        guard let mac = values["mac"], Self.isId(mac), let name = values["name"], let code = values["code"], let address = values["url"],
              Data(base64url: code)?.count == 32
        else { throw .notALink }
        guard let url = Address.local(address, debug: debug) else { throw .refused }
        let cert = values["cert"]
        guard url.scheme == "https" ? cert.flatMap({ Data(base64url: $0) })?.count == 32 : cert == nil else { throw .refused }
        self.mac = mac
        self.name = name
        self.url = url
        self.cert = cert
        self.code = code
    }

    /// Ids name files and keychain items, and are lines of what's signed.
    static func isId(_ text: String) -> Bool {
        (1...64).contains(text.utf8.count) && text.utf8.allSatisfy {
            switch $0 {
            case UInt8(ascii: "a")...UInt8(ascii: "z"), UInt8(ascii: "A")...UInt8(ascii: "Z"), UInt8(ascii: "0")...UInt8(ascii: "9"),
                 UInt8(ascii: "_"), UInt8(ascii: "-"): true
            default: false
            }
        }
    }
}
