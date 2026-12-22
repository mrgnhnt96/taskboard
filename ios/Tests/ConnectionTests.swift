import Foundation
import Network
import Testing
@testable import Taskboard

/// Which addresses the app talks to, and which it picks.
struct ConnectionTests {
    static var file: [String: Any] { Fixtures.object("connection") }

    @Test func addresses() throws {
        for one in Self.file["addresses"] as! [[String: Any]] {
            let text = Fixtures.text(one, "url"), isLocal = Fixtures.text(one, "field") == "local_url"
            for (debug, name) in [(false, "release"), (true, "debug")] {
                let taken = isLocal ? Address.local(text, debug: debug) : Address.away(text)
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

    @Test(arguments: ["https://ts.net", "https://.ts.net", "https://evilts.net", "https://studio.ts.net.example.com", "http://studio.tail1.ts.net"])
    func notTailscale(_ text: String) { #expect(Address.away(text) == nil) }

    @Test func fingerprint() throws {
        let cert = Self.file["certificate"] as! [String: Any]
        #expect(Pin.fingerprint(try #require(Data(base64Encoded: Fixtures.text(cert, "der")))) == Fixtures.text(cert, "fingerprint"))
    }

    @Test func bonjour() {
        let bonjour = Self.file["bonjour"] as! [String: Any], saved = bonjour["saved"] as! [String: String]
        #expect(Bonjour.service == Fixtures.text(bonjour, "service"))
        #expect(Bundle.main.object(forInfoDictionaryKey: "NSBonjourServices") as? [String] == [Bonjour.service])
        for one in bonjour["found"] as! [[String: Any]] {
            let matches = Bonjour.matches(one["record"] as! [String: String], mac: saved["mac"]!, cert: saved["cert"]!)
            #expect(matches == one["matches"] as! Bool, "\(one["name"]!)")
        }
    }

    @Test func reach() async {
        let new = URL(string: "https://192.168.1.77:8443")!
        for one in Self.file["reach"] as! [[String: Any]] {
            let connects = one["connects"] as! [String], onLocal = one["on_local_network"] as! Bool, allowed = one["permission"] as! Bool
            let ways: [URL: String] = [StandInMac.local: "local_url", new: "bonjour", StandInMac.away: "away_url"]
            let look: Look? = !allowed ? .denied : connects.contains("bonjour") ? .found(new) : nil
            let reach = Reach(
                mac: StandInMac.id, cert: "cert", local: StandInMac.local, away: (one["away_url"] as? String).flatMap(Address.away),
                onLocalNetwork: onLocal, surroundings: StandInSurroundings(onLocalNetwork: onLocal, look: look.map { [StandInMac.id: $0] } ?? [:]),
                pace: .quick, answers: { connects.contains(ways[$0]!) }
            )
            switch await reach.find() {
            case let .route(route): #expect(route.way.rawValue == one["uses"] as? String, "\(one["name"]!)")
            case let .unreachable(why):
                #expect(why.rawValue == one["reason"] as? String, "\(one["name"]!)")
                #expect(one["uses"] is NSNull, "\(one["name"]!)")
            }
        }
    }

    @Test func addressOfAService() {
        #expect(Bonjour.url(.ipv4(.init("192.168.1.20")!), 8443) == StandInMac.local)
        #expect(Bonjour.url(.ipv6(.init("fd12:3456:789a::20")!), 8443)?.absoluteString == "https://[fd12:3456:789a::20]:8443")
        #expect(Bonjour.url(.ipv6(.init("fe80::1%en0")!), 8443) == nil)
        #expect(Bonjour.url(.ipv4(.init("203.0.113.7")!), 8443) == nil)
    }
}
