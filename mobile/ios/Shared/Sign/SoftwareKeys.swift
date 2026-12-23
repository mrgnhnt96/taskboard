#if DEBUG && targetEnvironment(simulator)
import CryptoKit
import Foundation

/// Keys for a simulator, declared to the Mac as `software`. A released Mac app refuses them.
struct SoftwareKeys: KeyStore {
    func make() throws -> KeyPair {
        KeyPair(request: SoftwareKey(key: .init(), asksForFace: false), face: SoftwareKey(key: .init(), asksForFace: true))
    }

    func load(for mac: String) throws -> KeyPair? {
        guard let request = try Keychain.read("\(mac).request"), let face = try Keychain.read("\(mac).face") else { return nil }
        return KeyPair(
            request: SoftwareKey(key: try .init(rawRepresentation: request), asksForFace: false),
            face: SoftwareKey(key: try .init(rawRepresentation: face), asksForFace: true)
        )
    }
}

struct SoftwareKey: SigningKey {
    let key: P256.Signing.PrivateKey
    let asksForFace: Bool
    var type: KeyType { .software }
    var publicKey: String { key.publicKey.x963Representation.base64url }
    var stored: Data { key.rawRepresentation }

    /// The simulator's Face ID, when it has a face enrolled, so the prompt can be tried there.
    func unlock(_ face: FaceCheck) async throws {
        if asksForFace, Faces.enrolled != nil { try await face.pass() }
    }

    func sign(_ data: Data, face _: FaceCheck?) throws -> Data { try key.signature(for: data).rawRepresentation }
}
#endif
