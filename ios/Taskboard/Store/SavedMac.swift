import Foundation

/// A Mac this phone is connected to. Its keys are in the keychain, under its id.
struct SavedMac: Codable, Equatable, Sendable, Identifiable {
    struct Phone: Codable, Equatable, Sendable {
        /// The Mac's id for this phone.
        var id: String
        var name: String
    }

    let id: String
    var name: String
    var phone: Phone
    /// The fingerprint of its certificate. Nil only for a debug build's plain localhost address.
    var cert: String?
    var addresses: MacLink.Addresses
    /// The Mac removed this phone. It stays listed so it can be connected again.
    var removed = false
    /// When the Mac was last connected, so what's shown can say how old it is.
    var heard: Date?
}

/// Where the app keeps its files. None of them go into backups, and none can be read while the phone is locked.
struct Files: Sendable {
    let folder: URL

    /// The list of Macs. Losing it means pairing again.
    static let records = Files(folder: .applicationSupportDirectory.appending(path: "Macs"))
    /// What was last shown. iOS may clear it when space runs short.
    static let copies = Files(folder: .cachesDirectory.appending(path: "Macs"))
    /// An attached file, while it's shown.
    static let opened = Files(folder: .temporaryDirectory.appending(path: "Opened"))

    /// Whether a file is there, even while it can't be read.
    func has(_ name: String) -> Bool { FileManager.default.fileExists(atPath: folder.appending(path: name).path) }

    func read(_ name: String) -> Data? { try? Data(contentsOf: folder.appending(path: name)) }

    func write(_ data: Data, as name: String) {
        var file = folder.appending(path: name)
        try? FileManager.default.createDirectory(at: file.deletingLastPathComponent(), withIntermediateDirectories: true)
        try? data.write(to: file, options: [.atomic, .completeFileProtection])
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? file.setResourceValues(values)
    }

    func delete(_ name: String) { try? FileManager.default.removeItem(at: folder.appending(path: name)) }

    /// The names in a folder, last written first.
    func names(in name: String) -> [String] {
        let files = try? FileManager.default.contentsOfDirectory(
            at: folder.appending(path: name), includingPropertiesForKeys: [.contentModificationDateKey]
        )
        let dated = (files ?? []).map { ($0, (try? $0.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate) }
        return dated.sorted { ($0.1 ?? .distantPast) > ($1.1 ?? .distantPast) }.map { "\(name)/\($0.0.lastPathComponent)" }
    }
}
