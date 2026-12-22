import Foundation
import Observation
import QuickLook
import SwiftUI
import UniformTypeIdentifiers

/// Gets an attached file from its Mac, one at a time, and has it on this phone only while it's shown.
@MainActor @Observable
final class AttachedFile {
    /// The attachment that's on its way.
    private(set) var opening: Int?
    /// Why one didn't open.
    private(set) var trouble: (of: Int, what: Doing.Trouble)?
    /// Quick Look shows this, and makes it nil when it's closed.
    var shown: URL? {
        didSet { if let oldValue, oldValue != shown { try? FileManager.default.removeItem(at: oldValue) } }
    }
    @ObservationIgnored private var task: Task<Void, Never>?

    func open(_ one: Attachment, at target: String, on mac: MacStore) {
        guard opening != one.id, shown == nil else { return }
        stop()
        opening = one.id
        trouble = nil
        Haptic.press.play()
        task = Task {
            do throws(MacError) {
                let answer = try await mac.send(Call(target: target))
                guard !Task.isCancelled else { return }
                shown = mac.opened.keepOnly(answer.body, as: Self.name(one.title, answer))
                if shown == nil { trouble = (one.id, .init(words: "Not opened. This iPhone couldn’t save it.", again: "Open again")) }
            } catch {
                guard !Task.isCancelled else { return }
                trouble = Self.trouble(error, on: mac).map { (one.id, $0) }
            }
            opening = nil
            if trouble != nil { Haptic.refused.play() }
        }
    }

    /// Nobody waits for it any more.
    func stop() {
        task?.cancel()
        opening = nil
    }

    static func trouble(_ error: MacError, on mac: MacStore) -> Doing.Trouble? {
        if case let .refused(refusal) = error, refusal.code == .tooBig { return .init(words: "Too big to open here. Open it on \(mac.name).") }
        return Doing.trouble(.open, error, on: mac)
    }

    /// Quick Look goes by the ending and shows the rest as the title.
    static func name(_ title: String, _ answer: Answer) -> String {
        let mime = (answer.header("Content-Type") ?? "").prefix { $0 != ";" }
        var type = UTType(mimeType: String(mime)) ?? .data
        // The Mac sends any text as plain, so a saved page is told by how it starts.
        if type == .plainText, isPage(answer.body) { type = .html }
        let safe = title.components(separatedBy: CharacterSet(charactersIn: "/:\\").union(.controlCharacters)).joined(separator: "-")
        let name = String(safe.drop { $0 == "." || $0 == " " }.prefix(60)), ending = (name as NSString).pathExtension
        if !ending.isEmpty, UTType(filenameExtension: ending) == type { return name }
        return (name.isEmpty ? "Attachment" : name) + (type.preferredFilenameExtension.map { ".\($0)" } ?? "")
    }

    private static func isPage(_ body: Data) -> Bool {
        let start = String(decoding: body.prefix(512), as: UTF8.self).trimmingCharacters(in: .whitespacesAndNewlines.union(["\u{FEFF}"])).lowercased()
        return start.hasPrefix("<!doctype html") || start.hasPrefix("<html")
    }
}

extension Files {
    /// Writes a file in place of any other there: one may be left from when the app was closed. Nil when it can't.
    fileprivate func keepOnly(_ data: Data, as name: String) -> URL? {
        try? FileManager.default.removeItem(at: folder)
        write(data, as: name)
        return has(name) ? folder.appending(path: name) : nil
    }
}

extension View {
    /// Shows the attached file that was opened from this page, over it.
    func shows(_ file: AttachedFile) -> some View { modifier(FileShown(file: file)) }
}

private struct FileShown: ViewModifier {
    @Bindable var file: AttachedFile

    func body(content: Content) -> some View { content.quickLookPreview($file.shown).onDisappear { file.stop() } }
}
