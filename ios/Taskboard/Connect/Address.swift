import Foundation
import Network

/// The addresses this app may talk to. Anything else is refused, wherever it came from.
enum Address {
    #if DEBUG
    static let debugBuild = true
    #else
    static let debugBuild = false
    #endif

    /// `https`, a port, and an IP address that only exists on a private network. A debug build also takes this Mac's own
    /// localhost, plain `http` included.
    static func local(_ text: String, debug: Bool = debugBuild) -> URL? {
        guard let parts = plain(text), let host = parts.host, parts.port != nil else { return nil }
        if debug, host == "localhost" || host == "127.0.0.1" { return parts.url }
        guard parts.scheme == "https", isPrivate(host) else { return nil }
        return parts.url
    }

    /// `https` to a Tailscale name.
    static func away(_ text: String) -> URL? {
        guard let parts = plain(text), parts.scheme == "https", let host = parts.host?.lowercased() else { return nil }
        guard host.hasSuffix(".ts.net"), host != ".ts.net" else { return nil }
        return parts.url
    }

    /// True for an address whose certificate has to be the pinned one.
    static func isLocal(_ url: URL) -> Bool { local(url.absoluteString) != nil }

    /// A scheme, a host and maybe a port, with nothing else in it.
    private static func plain(_ text: String) -> URLComponents? {
        guard let parts = URLComponents(string: text), ["http", "https"].contains(parts.scheme),
              parts.user == nil, parts.password == nil, parts.query == nil, parts.fragment == nil, parts.path.isEmpty
        else { return nil }
        return parts
    }

    private static func isPrivate(_ host: String) -> Bool {
        if host.hasPrefix("["), host.hasSuffix("]") {
            let inside = host.dropFirst().dropLast()
            guard !inside.contains("%"), let first = IPv6Address(String(inside))?.rawValue.first else { return false }
            return first & 0xfe == 0xfc
        }
        let octets = host.split(separator: ".", omittingEmptySubsequences: false).map { UInt8($0) }
        guard octets.count == 4, !octets.contains(nil), octets.map({ String($0!) }).joined(separator: ".") == host else { return false }
        return switch (octets[0]!, octets[1]!) {
        case (10, _), (172, 16...31), (192, 168), (169, 254): true
        default: false
        }
    }
}

extension URL {
    /// The address with a request's target after it, exactly as written.
    func appending(target: String) -> URL? { URL(string: absoluteString + target) }
}
