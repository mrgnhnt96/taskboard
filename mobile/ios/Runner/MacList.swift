import Foundation

/// A Mac this phone is connected to, as Dart saves it. Its keys are in the keychain, under its id.
struct SavedMac: Codable, Equatable, Sendable, Identifiable {
    struct Phone: Codable, Equatable, Sendable {
        /// The Mac's id for this phone.
        var id: String
        var name: String
    }

    struct Addresses: Codable, Equatable, Sendable {
        var local: URL?
        var away: URL?
    }

    let id: String
    /// What the Mac calls itself.
    var name: String
    /// What the owner calls it on this phone.
    var nickname: String?
    var phone: Phone
    /// The fingerprint of its certificate. Nil only for a debug build's plain localhost address.
    var cert: String?
    var addresses: Addresses
    /// The Mac removed this phone. It stays listed so it can be connected again.
    var removed: Bool
    /// When the Mac was last connected.
    var heard: Date?
    var picture: MacFace.Picture?

    /// What it's called in the app.
    var shown: String { nickname ?? name }
}

/// The saved list of Macs, for what has to reach one without starting Flutter. Only Dart writes it.
enum MacList {
    static var file: URL { Folder.records.url.appending(path: "macs.json") }

    /// Throws while the phone is locked. Empty when no Mac was ever connected.
    static func read(_ file: URL = file) throws -> [SavedMac] {
        guard FileManager.default.fileExists(atPath: file.path) else { return [] }
        return try JSONDecoder.phone.decode([SavedMac].self, from: Data(contentsOf: file))
    }
}
