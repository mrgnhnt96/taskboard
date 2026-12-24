import UIKit
import UserNotifications

/// How a Mac is shown in notifications: `lib/store/mac_face.dart` writes these. The app and its extension both read them,
/// so this is in both and needs nothing else.
struct MacFace: Codable, Equatable, Sendable {
    /// One or the other. Neither for a kind this version doesn't know.
    struct Picture: Codable, Equatable, Sendable {
        var emoji: String?
        /// Its file in the shared folder.
        var photo: String?
    }

    let id: String
    /// Nil when there's no other Mac to tell it from.
    var name: String?
    var picture: Picture?

    /// Nil before the phone is first unlocked, and for a Mac that isn't connected any more.
    static func of(_ mac: String, in folder: URL = SharedFolder.url) -> MacFace? {
        guard let data = try? Data(contentsOf: folder.appending(path: "faces.json")) else { return nil }
        return try? JSONDecoder().decode([MacFace].self, from: data).first { $0.id == mac }
    }

    /// Its picture, to go with one notification.
    func attachment(in folder: URL = SharedFolder.url) -> UNNotificationAttachment? {
        // iOS takes the file away, so it gets one of its own.
        let made = FileManager.default.temporaryDirectory.appending(path: UUID().uuidString)
        if let photo = picture?.photo {
            let copy = made.appendingPathExtension("jpg")
            guard (try? FileManager.default.copyItem(at: folder.appending(path: photo), to: copy)) != nil else { return nil }
            return try? UNNotificationAttachment(identifier: "mac", url: copy)
        }
        if let emoji = picture?.emoji {
            let copy = made.appendingPathExtension("png")
            guard (try? Self.tile(emoji).write(to: copy)) != nil else { return nil }
            return try? UNNotificationAttachment(identifier: "mac", url: copy)
        }
        return nil
    }

    /// An emoji on a light tile, which shows on a light and a dark notification.
    private static func tile(_ emoji: String) -> Data {
        let side = 240.0, format = UIGraphicsImageRendererFormat()
        format.scale = 1
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).pngData { context in
            UIColor(red: 0xE9 / 255, green: 0xEC / 255, blue: 0xF0 / 255, alpha: 1).setFill()
            context.fill(CGRect(x: 0, y: 0, width: side, height: side))
            let text = NSAttributedString(string: emoji, attributes: [.font: UIFont.systemFont(ofSize: side * 0.7)]), size = text.size()
            text.draw(at: CGPoint(x: (side - size.width) / 2, y: (side - size.height) / 2))
        }
    }
}

/// The one folder both the app and its extension can read, and the only one that opens while the phone is locked.
enum SharedFolder {
    static let group = "group.com.mrgnhnt.taskboard.ios"

    static var url: URL {
        let shared = FileManager.default.containerURL(forSecurityApplicationGroupIdentifier: group)
        return (shared ?? .applicationSupportDirectory).appending(path: "Shared")
    }
}

extension UNNotificationContent {
    /// The same with its Mac's name and picture. One of an unknown Mac stays as it is.
    func from(_ folder: URL = SharedFolder.url) -> UNNotificationContent {
        guard let tb = userInfo["tb"] as? [String: Any], let mac = tb["mac"] as? String, let face = MacFace.of(mac, in: folder),
              let content = mutableCopy() as? UNMutableNotificationContent
        else { return self }
        if let name = face.name {
            // An older Mac sends no project.
            let project = tb["project"] as? String ?? subtitle
            content.subtitle = project.isEmpty ? name : "\(name) · \(project)"
        }
        // The Mac names itself here, by its own name.
        if tb["kind"] as? String == "idle", let on = body.range(of: " ready on ") {
            content.body = "\(body[..<on.lowerBound]) ready"
        }
        if let picture = face.attachment(in: folder) { content.attachments = [picture] }
        return content
    }
}
