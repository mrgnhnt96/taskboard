@preconcurrency import AVFoundation
import CryptoKit
@preconcurrency import Flutter
import ImageIO
import PhotosUI
import UIKit
import UniformTypeIdentifiers

/// Takes pictures and files to go with something new, from iOS's own pickers, the camera and what was copied. They're
/// kept beside the drafts.
@MainActor
final class PickChannel {
    private let channel: FlutterMethodChannel

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/pick", binaryMessenger: messenger)
        channel.setMethodCallHandler { call, answer in
            switch call.method {
            case "copied": answer(Clipboard.holds)
            case "pick":
                let asked = call.arguments as? [String: Any] ?? [:]
                let from = asked["from"] as? String ?? "", most = asked["at_most"] as? Int ?? 1, limit = asked["limit"] as? Int ?? 0
                Task { @MainActor in answer(await Self.pick(from, atMost: most, limit: limit).answer) }
            case "square": Task { @MainActor in answer(await SquarePicker().pick().map(FlutterStandardTypedData.init(bytes:))) }
            case "emoji": Task { @MainActor in answer(await EmojiKeyboard.pick()) }
            case "emoji_done":
                EmojiKeyboard.close()
                answer(nil)
            default: answer(FlutterMethodNotImplemented)
            }
        }
    }

    private static func pick(_ from: String, atMost most: Int, limit: Int) async -> Picks {
        var picks = Picks()
        switch from {
        case "photos":
            let photos = await PhotoPicker().pick(atMost: most)
            for photo in photos { picks.add(await take(photo, name: nil, limit: limit)) }
        case "paste":
            let copied = UIPasteboard.general.itemProviders
            for one in copied.prefix(most) { picks.add(await take(one, name: one.suggestedName, limit: limit)) }
            picks.isOverfull = copied.count > most
        case "files":
            let files = await FilePicker().pick(isOne: most == 1)
            for file in files.prefix(most) { picks.add(await take(file, limit: limit)) }
            for file in files { try? FileManager.default.removeItem(at: file) }
            picks.isOverfull = files.count > most
        case "camera":
            // A simulator has none.
            guard AVCaptureDevice.default(for: .video) != nil, UIImagePickerController.isSourceTypeAvailable(.camera) else {
                picks.trouble = "noCamera"
                break
            }
            guard await AVCaptureDevice.requestAccess(for: .video) else {
                picks.trouble = "cameraOff"
                break
            }
            guard let picture = await CameraPicker().pick() else { break }
            picks.add(await take(picture, limit: limit))
        default: break
        }
        return picks
    }

    private static func take(_ one: NSItemProvider, name: String?, limit: Int) async -> Taken {
        let types = one.registeredTypeIdentifiers.compactMap { UTType($0) }
        guard let type = types.first(where: { $0.conforms(to: .image) }) ?? types.first(where: { $0.conforms(to: .data) }) else {
            return .unreadable
        }
        return await withCheckedContinuation { done in
            // The file is there only until this returns.
            _ = one.loadFileRepresentation(forTypeIdentifier: type.identifier) { file, _ in
                done.resume(returning: file.map { Taken($0, type: type, name: name, limit: limit) } ?? .unreadable)
            }
        }
    }

    private static func take(_ file: URL, limit: Int) async -> Taken {
        await Task.detached {
            let type = UTType(filenameExtension: file.pathExtension) ?? .data
            return Taken(file, type: type, name: file.lastPathComponent, limit: limit)
        }.value
    }

    private static func take(_ picture: UIImage, limit: Int) async -> Taken {
        await Task.detached {
            let file = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
            defer { try? FileManager.default.removeItem(at: file) }
            guard let data = picture.jpegData(compressionQuality: 0.9), (try? data.write(to: file)) != nil else { return .unreadable }
            return Taken(file, type: .jpeg, name: nil, limit: limit)
        }.value
    }
}

/// What came of picking, for Dart.
private struct Picks {
    var trouble: String?
    /// More were picked than there's room for.
    var isOverfull = false
    private var all: [[String: Any]] = []
    private var tooBig: [[String: Any]] = []

    mutating func add(_ taken: Taken) {
        switch taken {
        case let .kept(id, name, ending, bytes, sha256, isPicture):
            var one: [String: Any] = ["id": id, "ending": ending, "bytes": bytes, "sha256": sha256, "picture": isPicture]
            one["name"] = name
            all.append(one)
        case let .tooBig(name, bytes):
            var one: [String: Any] = ["bytes": bytes]
            one["name"] = name
            tooBig.append(one)
        case .unreadable: trouble = "unreadable"
        }
    }

    var answer: [String: Any] {
        var answer: [String: Any] = ["all": all, "too_big": tooBig]
        answer["trouble"] = trouble ?? (isOverfull ? "tooMany" : nil)
        return answer
    }
}

private enum Taken: Sendable {
    case kept(id: String, name: String?, ending: String, bytes: Int, sha256: String, isPicture: Bool)
    case tooBig(name: String?, bytes: Int)
    case unreadable

    /// Copies it to the drafts. It takes a while, so it isn't for the main thread.
    init(_ file: URL, type: UTType, name: String?, limit: Int) {
        var file = file, type = type
        let isPicture = type.conforms(to: .image) && CGImageSourceCreateWithURL(file as CFURL, nil).map(CGImageSourceGetCount) ?? 0 > 0
        // What an iPhone's camera makes can't be read everywhere.
        let isOdd = isPicture && [UTType.heic, .heif, .rawImage].contains { type.conforms(to: $0) }
        let jpeg = isOdd ? Self.jpeg(file) : nil
        defer { if let jpeg { try? FileManager.default.removeItem(at: jpeg) } }
        if let jpeg {
            file = jpeg
            type = .jpeg
        }
        let ending = type == .jpeg ? "jpg" : type.preferredFilenameExtension ?? ""
        let full = name.map { name in
            if jpeg != nil { return (name as NSString).deletingPathExtension + ".jpg" }
            return (name as NSString).pathExtension.isEmpty && !ending.isEmpty ? "\(name).\(ending)" : name
        }
        guard let bytes = try? file.resourceValues(forKeys: [.fileSizeKey]).fileSize else {
            self = .unreadable
            return
        }
        guard bytes <= limit else {
            self = .tooBig(name: full, bytes: bytes)
            return
        }
        let id = UUID().uuidString.lowercased()
        guard let sha256 = Self.copy(file, as: id) else {
            self = .unreadable
            return
        }
        self = .kept(id: id, name: full, ending: ending, bytes: bytes, sha256: sha256, isPicture: isPicture)
    }

    /// The same picture, the right way up, as nearly everything can show it.
    private static func jpeg(_ file: URL) -> URL? {
        let made = FileManager.default.temporaryDirectory.appending(path: "\(UUID().uuidString).jpg")
        guard let picture = CGImageSourceCreateWithURL(file as CFURL, nil),
              let writer = CGImageDestinationCreateWithURL(made as CFURL, UTType.jpeg.identifier as CFString, 1, nil) else { return nil }
        CGImageDestinationAddImageFromSource(
            writer, picture, CGImageSourceGetPrimaryImageIndex(picture),
            [kCGImageDestinationLossyCompressionQuality: 0.9] as CFDictionary
        )
        return CGImageDestinationFinalize(writer) ? made : nil
    }

    /// Copies it piece by piece, for the folder's own protection and its SHA-256 on the way.
    private static func copy(_ file: URL, as id: String) -> String? {
        let folder = Folder.drafts.url.appending(path: "attached"), copy = folder.appending(path: id)
        do {
            try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
            try Data().write(to: copy)
            let from = try FileHandle(forReadingFrom: file), to = try FileHandle(forWritingTo: copy)
            defer {
                try? from.close()
                try? to.close()
            }
            var hash = SHA256()
            while let piece = try from.read(upToCount: 1 << 20), !piece.isEmpty {
                hash.update(data: piece)
                try to.write(contentsOf: piece)
            }
            return hash.finalize().map { String(format: "%02x", $0) }.joined()
        } catch {
            try? FileManager.default.removeItem(at: copy)
            return nil
        }
    }
}

/// What was copied, by its kinds alone: iOS tells the owner once its contents are read.
@MainActor
private enum Clipboard {
    static var holds: String? {
        let board = UIPasteboard.general
        if board.hasImages { return "picture" }
        let types = board.types.compactMap { UTType($0) }
        if types.contains(where: { $0.conforms(to: .fileURL) }) { return "file" }
        // Words and links are pasted into the text.
        let isWords = board.hasStrings || board.hasURLs || types.contains { $0.conforms(to: .text) || $0.conforms(to: .url) }
        return !isWords && types.contains { $0.conforms(to: .data) } ? "file" : nil
    }
}

/// One of iOS's pickers over the app. It answers once, also when it's swiped away.
@MainActor
class Picking<Picked>: NSObject, UIAdaptivePresentationControllerDelegate {
    private var done: CheckedContinuation<Picked?, Never>?

    func present(_ picker: UIViewController) async -> Picked? {
        guard let over = FilePreview.top else { return nil }
        return await withCheckedContinuation { done in
            self.done = done
            over.present(picker, animated: true)
            picker.presentationController?.delegate = self
        }
    }

    func finish(_ picked: sending Picked?) {
        done?.resume(returning: picked)
        done = nil
    }

    func presentationControllerDidDismiss(_: UIPresentationController) { finish(nil) }
}

private final class PhotoPicker: Picking<[NSItemProvider]>, PHPickerViewControllerDelegate {
    /// It shows the photos without a permission: the app gets only the chosen ones.
    func pick(atMost most: Int) async -> [NSItemProvider] {
        var choices = PHPickerConfiguration()
        choices.filter = .images
        choices.selectionLimit = most
        choices.preferredAssetRepresentationMode = .current
        let picker = PHPickerViewController(configuration: choices)
        picker.delegate = self
        return await present(picker) ?? []
    }

    func picker(_ picker: PHPickerViewController, didFinishPicking results: [PHPickerResult]) {
        picker.dismiss(animated: true)
        finish(results.map(\.itemProvider))
    }
}

private final class FilePicker: Picking<[URL]>, UIDocumentPickerDelegate {
    func pick(isOne: Bool) async -> [URL] {
        let picker = UIDocumentPickerViewController(forOpeningContentTypes: [.data], asCopy: true)
        picker.allowsMultipleSelection = !isOne
        picker.delegate = self
        return await present(picker) ?? []
    }

    func documentPicker(_: UIDocumentPickerViewController, didPickDocumentsAt urls: [URL]) { finish(urls) }
    func documentPickerWasCancelled(_: UIDocumentPickerViewController) { finish(nil) }
}

private final class CameraPicker: Picking<UIImage>, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    func pick() async -> UIImage? {
        let picker = UIImagePickerController()
        picker.sourceType = .camera
        picker.delegate = self
        return await present(picker)
    }

    func imagePickerController(
        _ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        picker.dismiss(animated: true)
        finish(info[.originalImage] as? UIImage)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        finish(nil)
    }
}
