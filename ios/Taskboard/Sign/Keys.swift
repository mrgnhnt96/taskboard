import CryptoKit
import Foundation
import LocalAuthentication
import Security

enum KeyType: String, Codable, Sendable {
    case secureEnclave = "secure_enclave"
    case software
}

/// One P-256 key. Its private half never leaves where it was made.
protocol SigningKey: Sendable {
    var type: KeyType { get }
    /// The uncompressed point, base64url.
    var publicKey: String { get }
    /// What the keychain keeps. For a Secure Enclave key it's sealed, and useless on any other device.
    var stored: Data { get }
    /// Asks for a face, unless this check already passed. Only the Face ID key does anything here.
    func unlock(_ face: FaceCheck) async throws
    /// The 64 bytes `r || s`. The Face ID key needs a check that passed `unlock`.
    func sign(_ data: Data, face: FaceCheck?) throws -> Data
}

extension SigningKey {
    func unlock(_: FaceCheck) async throws {}
}

/// This phone's two keys for one Mac.
struct KeyPair: Sendable {
    /// Signs every request.
    let request: any SigningKey
    /// Signs what starts work or cuts a release, behind Face ID.
    let face: any SigningKey
    /// The faces enrolled on the phone when the Face ID key was made.
    var faces: Data?
}

/// Makes this phone's keys, and keeps a pair for each Mac.
protocol KeyStore: Sendable {
    /// A new pair, not kept yet: a Mac that turns this phone down leaves the pair it already had alone.
    func make() throws -> KeyPair
    func keep(_ keys: KeyPair, for mac: String) throws
    func load(for mac: String) throws -> KeyPair?
    func forget(_ mac: String)
}

extension KeyStore {
    func keep(_ keys: KeyPair, for mac: String) throws {
        try Keychain.save(keys.request.stored, as: "\(mac).request")
        try Keychain.save(keys.face.stored, as: "\(mac).face")
        try Keychain.save(keys.faces ?? Data(), as: "\(mac).faces")
    }

    func forget(_ mac: String) {
        for part in ["request", "face", "faces"] { Keychain.delete("\(mac).\(part)") }
    }
}

enum KeyError: Error, Equatable {
    case notMade(String)
    case keychain(OSStatus)
    /// The owner closed the Face ID prompt, or it didn't know them.
    case cancelled
    /// The faces enrolled on the phone changed, which destroys the key: this Mac has to be paired again.
    case facesChanged
    /// Face ID is locked, or the owner doesn't let the app use it.
    case faceUnavailable
}

/// The keys this build uses. Only a debug build on a simulator, which has no Secure Enclave to rely on, uses software
/// keys. That's settled when the app is compiled, so no setting or Mac can ask for them.
enum Keys {
    #if DEBUG && targetEnvironment(simulator)
    static let store: any KeyStore = SoftwareKeys()
    #else
    static let store: any KeyStore = EnclaveKeys()
    #endif
}

// MARK: - Secure Enclave

struct EnclaveKeys: KeyStore {
    func make() throws -> KeyPair {
        let request = try SecureEnclave.P256.Signing.PrivateKey(accessControl: access([.privateKeyUsage]))
        let face = try SecureEnclave.P256.Signing.PrivateKey(accessControl: access([.privateKeyUsage, .biometryCurrentSet]))
        let faces = Faces.enrolled
        return KeyPair(request: EnclaveKey(key: request), face: EnclaveFaceKey(key: face, faces: faces), faces: faces)
    }

    func load(for mac: String) throws -> KeyPair? {
        guard let request = try Keychain.read("\(mac).request"), let face = try Keychain.read("\(mac).face") else { return nil }
        let faces = try Keychain.read("\(mac).faces").flatMap { $0.isEmpty ? nil : $0 }
        return KeyPair(
            request: EnclaveKey(key: try .init(dataRepresentation: request)),
            face: EnclaveFaceKey(key: try .init(dataRepresentation: face), faces: faces),
            faces: faces
        )
    }

    private func access(_ flags: SecAccessControlCreateFlags) throws -> SecAccessControl {
        var error: Unmanaged<CFError>?
        guard let access = SecAccessControlCreateWithFlags(nil, kSecAttrAccessibleWhenUnlockedThisDeviceOnly, flags, &error) else {
            throw KeyError.notMade(error?.takeRetainedValue().localizedDescription ?? "")
        }
        return access
    }
}

private struct EnclaveKey: SigningKey {
    let key: SecureEnclave.P256.Signing.PrivateKey
    var type: KeyType { .secureEnclave }
    var publicKey: String { key.publicKey.x963Representation.base64url }
    var stored: Data { key.dataRepresentation }

    func sign(_ data: Data, face _: FaceCheck?) throws -> Data { try key.signature(for: data).rawRepresentation }
}

private struct EnclaveFaceKey: SigningKey {
    let key: SecureEnclave.P256.Signing.PrivateKey
    /// The faces enrolled when the key was made.
    let faces: Data?
    var type: KeyType { .secureEnclave }
    var publicKey: String { key.publicKey.x963Representation.base64url }
    var stored: Data { key.dataRepresentation }

    func unlock(_ face: FaceCheck) async throws {
        if let faces, let now = Faces.enrolled, now != faces { throw KeyError.facesChanged }
        try await face.pass()
    }

    func sign(_ data: Data, face: FaceCheck?) throws -> Data {
        do {
            let key = try SecureEnclave.P256.Signing.PrivateKey(dataRepresentation: stored, authenticationContext: face?.context)
            return try key.signature(for: data).rawRepresentation
        } catch {
            // The face passed, so what's left is a key that no longer works.
            throw KeyError.facesChanged
        }
    }
}

/// One Face ID prompt. Whatever is signed with it after it passed doesn't ask again.
final class FaceCheck: @unchecked Sendable {
    // Only `pass` and signing touch it, one after the other.
    let context = LAContext()
    private let reason: String

    /// `reason` says what the owner is about to do.
    init(_ reason: String) {
        self.reason = reason
        // The passcode doesn't unlock the key, so the prompt doesn't offer it.
        context.localizedFallbackTitle = ""
    }

    func pass() async throws {
        do {
            _ = try await context.evaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, localizedReason: reason)
        } catch {
            throw switch (error as? LAError)?.code {
            case .userCancel, .appCancel, .systemCancel, .userFallback, .authenticationFailed: KeyError.cancelled
            case .biometryNotEnrolled: KeyError.facesChanged
            default: KeyError.faceUnavailable
            }
        }
    }
}

enum Faces {
    /// Changes whenever a face is added or removed. Nil when Face ID isn't set up or can't be used now.
    static var enrolled: Data? {
        let context = LAContext()
        guard context.canEvaluatePolicy(.deviceOwnerAuthenticationWithBiometrics, error: nil) else { return nil }
        return context.domainState.biometry.stateHash
    }
}

// MARK: - Keychain

/// Small items that stay on this phone and can be read only while it's unlocked.
enum Keychain {
    private static func query(_ name: String) -> [CFString: Any] {
        [kSecClass: kSecClassGenericPassword, kSecAttrService: "com.mrgnhnt.taskboard.ios.keys", kSecAttrAccount: name]
    }

    static func save(_ data: Data, as name: String) throws {
        delete(name)
        var item = query(name)
        item[kSecValueData] = data
        item[kSecAttrAccessible] = kSecAttrAccessibleWhenUnlockedThisDeviceOnly
        let status = SecItemAdd(item as CFDictionary, nil)
        guard status == errSecSuccess else { throw KeyError.keychain(status) }
    }

    static func read(_ name: String) throws -> Data? {
        var item = query(name)
        item[kSecReturnData] = true
        var found: CFTypeRef?
        switch SecItemCopyMatching(item as CFDictionary, &found) {
        case errSecSuccess: return found as? Data
        case errSecItemNotFound: return nil
        case let status: throw KeyError.keychain(status)
        }
    }

    static func delete(_ name: String) {
        SecItemDelete(query(name) as CFDictionary)
    }
}
