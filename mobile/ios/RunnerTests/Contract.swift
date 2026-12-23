import Foundation

/// The contract's fixtures, from docs/phone-api. A debug build for a simulator carries them.
enum Contract {
    static func data(_ name: String) -> Data {
        try! Data(contentsOf: Bundle.main.url(forResource: name, withExtension: "json", subdirectory: "phone-api")!)
    }

    static func object(_ name: String) -> [String: Any] { try! JSONSerialization.jsonObject(with: data(name)) as! [String: Any] }
    static func objects(_ name: String) -> [[String: Any]] { try! JSONSerialization.jsonObject(with: data(name)) as! [[String: Any]] }
}
