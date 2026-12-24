import QuickLook
import UIKit
import UniformTypeIdentifiers

/// Shows an attached file over the app. It's on this phone only until that's closed.
@MainActor
final class FilePreview: NSObject, QLPreviewControllerDataSource, @preconcurrency QLPreviewControllerDelegate {
    private var file: URL?
    private var closed: (() -> Void)?

    /// False when the file can't be kept or shown. Otherwise `closed` is told once it's gone again.
    func show(_ data: Data, title: String, mime: String, closed: @escaping () -> Void) -> Bool {
        remove()
        let file = Folder.opened.ready().appending(path: Self.name(title, mime: mime, data))
        guard let over = Self.top, (try? data.write(to: file, options: .completeFileProtection)) != nil else { return false }
        self.file = file
        self.closed = closed
        let preview = QLPreviewController()
        preview.dataSource = self
        preview.delegate = self
        over.present(preview, animated: true)
        return true
    }

    /// One may be left from when the app was closed, so all of them go.
    private func remove() {
        try? FileManager.default.removeItem(at: Folder.opened.url)
        file = nil
        closed?()
        closed = nil
    }

    static var top: UIViewController? {
        let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
        var top = scenes.lazy.compactMap { $0.keyWindow?.rootViewController }.first
        while let next = top?.presentedViewController { top = next }
        return top
    }

    /// Quick Look goes by the ending and shows the rest as the title.
    private static func name(_ title: String, mime: String, _ data: Data) -> String {
        var type = UTType(mimeType: String(mime.prefix { $0 != ";" })) ?? .data
        // The Mac sends any text as plain, so a saved page is told by how it starts.
        if type == .plainText, isPage(data) { type = .html }
        let safe = title.components(separatedBy: CharacterSet(charactersIn: "/:\\").union(.controlCharacters)).joined(separator: "-")
        let whole = String(safe.drop { $0 == "." || $0 == " " }), ending = (whole as NSString).pathExtension
        // A long name keeps its ending: Quick Look goes by it.
        let isCut = whole.count > 60 && (1..<12).contains(ending.count)
        let name = isCut ? "\((whole as NSString).deletingPathExtension.prefix(59 - ending.count)).\(ending)" : String(whole.prefix(60))
        if !ending.isEmpty, UTType(filenameExtension: ending) == type { return name }
        return (name.isEmpty ? "Attachment" : name) + (type.preferredFilenameExtension.map { ".\($0)" } ?? "")
    }

    private static func isPage(_ data: Data) -> Bool {
        let start = String(decoding: data.prefix(512), as: UTF8.self)
            .trimmingCharacters(in: .whitespacesAndNewlines.union(["\u{FEFF}"])).lowercased()
        return start.hasPrefix("<!doctype html") || start.hasPrefix("<html")
    }

    func numberOfPreviewItems(in controller: QLPreviewController) -> Int { file == nil ? 0 : 1 }
    func previewController(_ controller: QLPreviewController, previewItemAt index: Int) -> any QLPreviewItem {
        (file ?? Folder.opened.url) as NSURL
    }

    func previewControllerDidDismiss(_ controller: QLPreviewController) { remove() }
}
