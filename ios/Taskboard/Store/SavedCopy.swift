import CryptoKit
import Foundation

/// What was last shown of one Mac, so it opens at once and can be read while the Mac can't be reached.
struct SavedCopy: Sendable {
    /// Pages kept for each Mac. The ones not written for the longest go first.
    private static let most = 300

    let mac: String
    var files = Files.copies

    func read(_ target: String) -> Data? { files.read(name(target)) }
    func write(_ data: Data, for target: String) { files.write(data, as: name(target)) }
    func delete(_ target: String) { files.delete(name(target)) }
    func clear() { files.delete(mac) }
    func prune() { files.names(in: mac).dropFirst(Self.most).forEach(files.delete) }

    private func name(_ target: String) -> String { "\(mac)/\(SHA256.hash(data: Data(target.utf8)).map { String(format: "%02x", $0) }.joined())" }
}
