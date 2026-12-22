import Foundation
import Testing
@testable import Taskboard

/// Opening a file that's kept on the Mac.
@MainActor
struct AttachedFileTests {
    private let target = "/tasks/files/12"
    private func answer(_ type: String, _ body: Data = Data([0x89, 0x50, 0xFF, 0x00])) -> Answer { Answer(status: 200, headers: ["Content-Type": type], body: body) }

    private func attached() throws -> Taskboard.Attachment {
        let all: Paged<Taskboard.Attachment> = try Fixtures.read("/phone/attachments?of=G3")
        return try #require(all.items.first { $0.file == target })
    }

    @Test func aFileIsShownAndThenGone() async throws {
        let setup = try Setup(), file = AttachedFile(), one = try attached(), sent = answer("image/png")
        try await setup.connect()
        setup.mac.set { $0.files[target] = sent }
        file.open(one, at: target, on: setup.store)
        #expect(file.opening == 12)
        try await eventually { file.shown != nil }
        let shown = try #require(file.shown)
        #expect(file.opening == nil && file.trouble == nil && shown.lastPathComponent == "Checkout with a card.png")
        #expect(try Data(contentsOf: shown) == sent.body, "Byte for byte")
        let asked = try #require(setup.mac.asked.last { $0.target == target })
        #expect(asked.headers["X-Phone-Signature"] != nil && !asked.face)
        file.shown = nil
        #expect(!FileManager.default.fileExists(atPath: shown.path))
    }

    @Test func whyAFileDidNotOpen() async throws {
        let setup = try Setup(), file = AttachedFile(), one = try attached(), sent = answer("image/png")
        try await setup.connect()
        func words(_ code: String) async throws -> Doing.Trouble? {
            setup.mac.set { $0.refuses[target] = code }
            file.open(one, at: target, on: setup.store)
            try await eventually { file.opening == nil }
            #expect(file.trouble?.of == 12 && file.shown == nil)
            return file.trouble?.what
        }
        #expect(try await words("too_big") == .init(words: "Too big to open here. Open it on Studio."))
        #expect(try await words("not_found") == .init(words: "Not opened. It’s no longer on Studio."))
        #expect(try await words("failed")?.again == "Open again")
        setup.mac.set { ($0.refuses, $0.files) = ([:], [target: sent]) }
        file.open(one, at: target, on: setup.store)
        try await eventually { file.shown != nil }
        #expect(file.trouble == nil)
    }

    @Test func leavingThePageStopsIt() async throws {
        let setup = try Setup(), file = AttachedFile(), one = try attached(), sent = answer("image/png")
        try await setup.connect()
        setup.mac.set { ($0.files, $0.fileTakes) = ([target: sent], .milliseconds(100)) }
        file.open(one, at: target, on: setup.store)
        try await eventually { setup.mac.asked.contains { $0.target == target } }
        file.stop()
        try await Task.sleep(for: .milliseconds(250))
        #expect(file.opening == nil && file.shown == nil && file.trouble == nil)
    }

    @Test func whatAFileIsCalled() {
        func name(_ title: String, _ type: String, _ body: String = "") -> String { AttachedFile.name(title, answer(type, Data(body.utf8))) }
        #expect(name("Checkout", "image/png") == "Checkout.png")
        #expect(name("shot.png", "image/png") == "shot.png")
        #expect(name("Notes", "text/plain; charset=utf-8", "Read <html>") == "Notes.txt")
        #expect(name("Saved page", "text/plain; charset=utf-8", "\n<!DOCTYPE html><html>") == "Saved page.html")
        #expect(name("page.html", "text/plain; charset=utf-8", "<html lang=en>") == "page.html")
        #expect(name("../a/b: c", "application/pdf") == "-a-b- c.pdf")
        #expect(name("", "application/pdf") == "Attachment.pdf")
        #expect(name(String(repeating: "é", count: 300), "image/png").utf8.count < 255)
    }
}
