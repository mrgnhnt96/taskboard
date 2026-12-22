#if DEBUG && targetEnvironment(simulator)
import Foundation

/// The contract's fixtures, from docs/phone-api. Only debug builds for a simulator carry them.
enum Fixtures {
    struct Route: Decodable, Sendable {
        var method: String
        var path: String
        var face: String
        var query: [String]?
        var body: [String]?
        var required: [String]

        /// Whether a target is this route's. A piece that starts with a colon stands for anything.
        func takes(_ path: String) -> Bool {
            let mine = full.split(separator: "/"), theirs = path.split(separator: "/")
            return mine.count == theirs.count && zip(mine, theirs).allSatisfy { $0.hasPrefix(":") || $0 == $1 }
        }

        private var full: String { path.hasPrefix("/tasks/files") ? path : Target.base + path }
    }

    struct Exchange: Sendable {
        var route: String
        var target: String
        var status: Int
        /// The request's body without its `request_id`.
        var body: Data?
        var face = false
        var answer: Data
    }

    static let routes: [Route] = {
        struct File: Decodable { var routes: [Route] }
        return try! JSONDecoder().decode(File.self, from: data("routes")).routes
    }()

    static let reads: [Exchange] = objects("reads").compactMap { read in
        guard let answer = read["answer"] as? [String: Any] else { return nil }
        return Exchange(route: text(read, "route"), target: text(read, "target"), status: read["status"] as! Int, answer: json(answer))
    }

    static let actions: [Exchange] = objects("actions").map { action in
        Exchange(
            route: text(action, "route"), target: text(action, "target"), status: action["status"] as! Int,
            body: withoutId(json(action["body"]!)), face: action["face"] as! Bool, answer: json(action["answer"]!)
        )
    }

    /// The first answer with each code.
    static let errors: [String: Answer] = objects("errors").reduce(into: [:]) { all, error in
        let answer = error["answer"] as! [String: Any], code = text(answer, "code")
        guard all[code] == nil else { return }
        all[code] = Answer(status: error["status"] as! Int, headers: error["headers"] as? [String: String] ?? [:], body: json(answer))
    }

    static func data(_ name: String) -> Data {
        try! Data(contentsOf: Bundle.main.url(forResource: name, withExtension: "json", subdirectory: "phone-api")!)
    }

    static func objects(_ name: String) -> [[String: Any]] { try! JSONSerialization.jsonObject(with: data(name)) as! [[String: Any]] }
    static func object(_ name: String) -> [String: Any] { try! JSONSerialization.jsonObject(with: data(name)) as! [String: Any] }
    static func json(_ value: Any) -> Data { try! JSONSerialization.data(withJSONObject: value, options: [.sortedKeys, .withoutEscapingSlashes]) }
    static func text(_ object: [String: Any], _ key: String) -> String { object[key] as! String }

    static func withoutId(_ body: Data) -> Data {
        guard var fields = try? JSONSerialization.jsonObject(with: body) as? [String: Any] else { return body }
        fields["request_id"] = nil
        return json(fields)
    }
}
#endif
