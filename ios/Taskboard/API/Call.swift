import Foundation

/// One request, before it's signed.
struct Call: Equatable, Sendable {
    var method = "GET"
    /// The path and query, exactly as sent and signed.
    var target: String
    var body: Data?
    /// It needs the Face ID key's signature too.
    var face = false
    /// What the Face ID prompt says it's for.
    var reason = "Allow this on your Mac"
    var headers: [String: String] = [:]
    var timeout: TimeInterval = 30
}

enum Target {
    static let base = "/tasks/api"

    /// Joins path pieces, each escaped by itself.
    static func path(_ pieces: String...) -> String {
        base + pieces.map { "/" + escape($0, keeping: "") }.joined()
    }

    /// Routes take a goal, task or backlog item by its number: `12` for `T12`.
    static func number(_ ref: String) -> String { String(ref.drop { $0.isLetter }) }

    static func query(_ path: String, _ items: [(String, String?)]) -> String {
        let query = items.compactMap { name, value in value.map { "\(name)=\(escape($0, keeping: ":"))" } }.joined(separator: "&")
        return query.isEmpty ? path : "\(path)?\(query)"
    }

    private static func escape(_ text: String, keeping more: String) -> String {
        let plain = CharacterSet(charactersIn: "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-._~" + more)
        return text.addingPercentEncoding(withAllowedCharacters: plain) ?? ""
    }
}
