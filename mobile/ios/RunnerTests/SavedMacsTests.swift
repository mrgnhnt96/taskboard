import XCTest

@testable import Runner

/// `test/saved/macs.json` is also read and written by `test/saved_macs_test.dart`.
final class SavedMacsTests: XCTestCase {
    private var sample: URL { Bundle(for: Self.self).url(forResource: "macs", withExtension: "json")! }

    func testReadsWhatDartWrites() throws {
        let macs = try MacList.read(sample)
        XCTAssertEqual(macs, [
            SavedMac(
                id: "ZXhhbXBsZS1tYWMtaWQtMQ", name: "Morgan's Mac Studio", nickname: "Work",
                phone: .init(id: "p7", name: "Morgan’s iPhone"), cert: "3q2-7wABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhs",
                addresses: .init(
                    local: URL(string: "https://192.168.1.20:7529"), away: URL(string: "https://studio.tail1234.ts.net")
                ),
                removed: false, heard: ISO8601DateFormatter().date(from: "2026-12-20T16:05:09Z"),
                picture: .init(emoji: "💼")
            ),
            SavedMac(
                id: "ZXhhbXBsZS1tYWMtaWQtMg", name: "MacBook", phone: .init(id: "p2", name: "iPhone"), cert: nil,
                addresses: .init(local: URL(string: "http://localhost:7530"), away: nil), removed: true, heard: nil,
                picture: .init(photo: "photos/1.jpg")
            ),
            SavedMac(
                id: "ZXhhbXBsZS1tYWMtaWQtMw", name: "Mac mini", phone: .init(id: "p1", name: "iPhone"),
                cert: "3q2-7wABAgMEBQYHCAkKCwwNDg8QERITFBUWFxgZGhs",
                addresses: .init(local: URL(string: "https://192.168.1.30:7529"), away: nil), removed: false, heard: nil
            ),
        ])
    }

    func testWritesWhatDartReads() throws {
        XCTAssertEqual(try JSONEncoder.phone.encode(MacList.read(sample)), try Data(contentsOf: sample))
    }

    func testNoListIsNoMacs() throws {
        XCTAssertEqual(try MacList.read(URL.temporaryDirectory.appending(path: "none.json")), [])
    }
}
