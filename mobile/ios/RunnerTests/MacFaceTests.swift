import UserNotifications
import XCTest

@testable import Runner

/// `test/saved/faces.json` is also written by `test/saved_macs_test.dart`.
final class MacFaceTests: XCTestCase {
    private let folder = URL.temporaryDirectory.appending(path: UUID().uuidString)
    private let named = "ZXhhbXBsZS1tYWMtaWQtMQ", withPhoto = "ZXhhbXBsZS1tYWMtaWQtMg", alone = "ZXhhbXBsZS1tYWMtaWQtMw"

    override func setUpWithError() throws {
        let sample = Bundle(for: Self.self).url(forResource: "faces", withExtension: "json")!
        try FileManager.default.createDirectory(at: folder.appending(path: "photos"), withIntermediateDirectories: true)
        try FileManager.default.copyItem(at: sample, to: folder.appending(path: "faces.json"))
        let photo = UIGraphicsImageRenderer(size: CGSize(width: 4, height: 4)).jpegData(withCompressionQuality: 1) { _ in }
        try photo.write(to: folder.appending(path: "photos/1.jpg"))
    }

    override func tearDown() { try? FileManager.default.removeItem(at: folder) }

    private func shown(_ mac: String, project: String? = "webapp", subtitle: String? = nil, kind: String = "question", body: String = "Which page?") -> UNNotificationContent {
        let content = UNMutableNotificationContent()
        (content.title, content.subtitle, content.body) = ("Question", subtitle ?? project ?? "", body)
        var tb: [String: Any] = ["mac": mac, "kind": kind]
        tb["project"] = project
        content.userInfo = ["tb": tb]
        return content.from(folder)
    }

    func testReadsWhatDartWrites() {
        XCTAssertEqual(MacFace.of(named, in: folder), MacFace(id: named, name: "Work", picture: .init(emoji: "💼")))
        XCTAssertEqual(MacFace.of(withPhoto, in: folder), MacFace(id: withPhoto, name: "MacBook", picture: .init(photo: "photos/1.jpg")))
        XCTAssertEqual(MacFace.of(alone, in: folder), MacFace(id: alone))
        XCTAssertNil(MacFace.of("other", in: folder))
    }

    func testNamesTheMacBeforeTheProject() {
        XCTAssertEqual(shown(named).subtitle, "Work · webapp")
        XCTAssertEqual(shown(alone).subtitle, "webapp")
        XCTAssertEqual(shown("other").subtitle, "webapp")
    }

    func testAnOlderMacSendsNoProject() {
        XCTAssertEqual(shown(named, project: nil).subtitle, "Work")
        XCTAssertEqual(shown(alone, project: nil).subtitle, "")
    }

    func testNothingIsRunningNamesTheMacOnce() {
        let idle = shown(named, project: nil, kind: "idle", body: "2 goals are ready on Studio")
        XCTAssertEqual([idle.subtitle, idle.body], ["Work", "2 goals are ready"])
        XCTAssertEqual(shown(alone, project: nil, kind: "idle", body: "1 goal is ready on Studio").body, "1 goal is ready")
        XCTAssertEqual(shown(named, body: "Is it ready on Monday?").body, "Is it ready on Monday?")
    }

    func testAddsThePicture() {
        XCTAssertEqual(shown(named).attachments.map(\.type), ["public.png"])
        XCTAssertEqual(shown(withPhoto).attachments.map(\.type), ["public.jpeg"])
        XCTAssertEqual(shown(alone).attachments, [])
        XCTAssertTrue(FileManager.default.fileExists(atPath: folder.appending(path: "photos/1.jpg").path))
    }

    func testKnowsAnEmoji() {
        for emoji in ["💼", "❤️", "👩‍👩‍👧", "🇳🇱", "1️⃣"] { XCTAssertTrue(Character(emoji).isEmoji, emoji) }
        for other in ["a", "1", "#", "❤"] { XCTAssertFalse(Character(other).isEmoji, other) }
    }
}
