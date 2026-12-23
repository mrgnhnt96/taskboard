import Foundation
import Network
import Testing
@testable import Runner

/// Which addresses on the local network Swift takes, and which of a Mac's it picks.
struct ConnectionTests {
    private static var file: [String: Any] { Contract.object("connection") }

    @Test func addresses() throws {
        for one in Self.file["addresses"] as! [[String: Any]] where one["field"] as! String == "local_url" {
            let text = one["url"] as! String
            for (debug, name) in [(false, "release"), (true, "debug")] {
                let taken = Address.local(text, debug: debug)
                #expect((taken != nil) == (one[name] as! Bool), "\(text) in \(name)")
                if let taken { #expect(taken.absoluteString == text) }
            }
        }
    }

    @Test(arguments: [
        "https://192.168.1.20:8443/", "https://192.168.1.20:8443/path", "https://me@192.168.1.20:8443", "https://192.168.1.20:8443?a=b",
        "https://192.168.001.020:8443", "https://0xc0a80114:8443", "https://192.168.1:8443", "https://[fe80::1]:8443", "https://[::1]:8443",
        "https://192.168.1.20.example.com:8443", "ftp://192.168.1.20:8443", "",
    ])
    func notLocal(_ text: String) { #expect(Address.local(text, debug: true) == nil) }

    @Test func fingerprint() throws {
        let cert = Self.file["certificate"] as! [String: Any]
        #expect(Pin.fingerprint(try #require(Data(base64Encoded: cert["der"] as! String))) == cert["fingerprint"] as! String)
    }

    @Test func bonjour() {
        let bonjour = Self.file["bonjour"] as! [String: Any], saved = bonjour["saved"] as! [String: String]
        #expect(Bonjour.service == bonjour["service"] as! String)
        // Flutter adds its own to a debug build, for its tools.
        let listed = Bundle.main.object(forInfoDictionaryKey: "NSBonjourServices") as? [String]
        #expect(listed?.filter { $0 != "_dartVmService._tcp" } == [Bonjour.service])
        for one in bonjour["found"] as! [[String: Any]] {
            let matches = Bonjour.matches(one["record"] as! [String: String], mac: saved["mac"]!, cert: saved["cert"]!)
            #expect(matches == one["matches"] as! Bool, "\(one["name"]!)")
        }
    }

    @Test func addressOfAService() {
        #expect(Bonjour.url(.ipv4(.init("192.168.1.20")!), 8443)?.absoluteString == "https://192.168.1.20:8443")
        #expect(Bonjour.url(.ipv6(.init("fd12:3456:789a::20")!), 8443)?.absoluteString == "https://[fd12:3456:789a::20]:8443")
        #expect(Bonjour.url(.ipv6(.init("fe80::1%en0")!), 8443) == nil)
        #expect(Bonjour.url(.ipv4(.init("203.0.113.7")!), 8443) == nil)
    }

    @Test func reach() async {
        let local = URL(string: "https://192.168.1.20:8443")!, new = URL(string: "https://192.168.1.77:8443")!
        for one in Self.file["reach"] as! [[String: Any]] {
            let connects = one["connects"] as! [String], onLocal = one["on_local_network"] as! Bool, allowed = one["permission"] as! Bool
            let away = (one["away_url"] as? String).flatMap(URL.init(string:))
            let reach = Reach(
                mac: "mac_1", cert: "cert", local: local, away: away, onLocalNetwork: onLocal,
                surroundings: Sees(look: !allowed ? .denied : connects.contains("bonjour") ? .found(new) : nil), pace: .quick,
                answers: { connects.contains($0 == local ? "local_url" : $0 == new ? "bonjour" : "away_url") }
            )
            switch await reach.find() {
            case let .route(route): #expect(route.way.rawValue == one["uses"] as? String, "\(one["name"]!)")
            case let .unreachable(why):
                #expect(why.rawValue == one["reason"] as? String, "\(one["name"]!)")
                #expect(one["uses"] is NSNull, "\(one["name"]!)")
            }
        }
    }

    /// What Bonjour finds, and it goes on looking after that.
    private struct Sees: Surroundings {
        var look: Look?
        func changes() -> AsyncStream<Bool> { AsyncStream { $0.yield(true) } }
        func look(for _: String, cert _: String) -> AsyncStream<Look> { AsyncStream { more in if let look { more.yield(look) } } }
        func isNear(_: URL) -> Bool { true }
    }
}
