@preconcurrency import Flutter

/// Dart's way to this phone's keys, which it knows by number. No private key ever crosses it.
@MainActor
final class KeysChannel {
    private let store: any KeyStore = Keys.store
    private let channel: FlutterMethodChannel
    private var pairs: [Int: KeyPair] = [:]
    /// The Face ID prompts that passed. Each one signs without asking again until Dart lets go of it.
    private var checks: [Int: FaceCheck] = [:]
    private var count = 0

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/keys", binaryMessenger: messenger)
        channel.setMethodCallHandler { [weak self] call, answer in
            guard let self else { return answer(FlutterMethodNotImplemented) }
            let asked = call.arguments as? [String: Any] ?? [:]
            Task {
                do {
                    answer(try await self.answer(call.method, asked))
                } catch {
                    answer(FlutterError(error))
                }
            }
        }
    }

    private func answer(_ method: String, _ asked: [String: Any]) async throws -> Any? {
        switch method {
        case "make":
            return hold(try store.make())
        case "load":
            return try store.load(for: try asked.text("mac")).map(hold)
        case "keep":
            try store.keep(try pair(asked), for: try asked.text("mac"))
        case "forget":
            store.forget(try asked.text("mac"))
        case "unlock":
            let check = FaceCheck(try asked.text("reason"))
            try await pair(asked).face.unlock(check)
            count += 1
            checks[count] = check
            return count
        case "sign":
            guard let data = asked["data"] as? FlutterStandardTypedData else { throw Unasked() }
            let keys = try pair(asked)
            guard let number = asked["check"] as? Int else { return FlutterStandardTypedData(bytes: try keys.request.sign(data.data, face: nil)) }
            guard let check = checks[number] else { throw Unasked() }
            return FlutterStandardTypedData(bytes: try keys.face.sign(data.data, face: check))
        case "release":
            if let number = asked["keys"] as? Int { pairs[number] = nil }
            if let number = asked["check"] as? Int { checks.removeValue(forKey: number)?.context.invalidate() }
        default:
            return FlutterMethodNotImplemented
        }
        return nil
    }

    private func hold(_ keys: KeyPair) -> [String: Any] {
        count += 1
        pairs[count] = keys
        return [
            "keys": count,
            "request": ["type": keys.request.type.rawValue, "public": keys.request.publicKey],
            "face": ["type": keys.face.type.rawValue, "public": keys.face.publicKey],
        ]
    }

    private func pair(_ asked: [String: Any]) throws -> KeyPair {
        guard let number = asked["keys"] as? Int, let pair = pairs[number] else { throw Unasked() }
        return pair
    }
}

/// Dart asked for something without saying what. Only a bug does that.
struct Unasked: Error {}

extension [String: Any] {
    func text(_ name: String) throws -> String {
        guard let text = self[name] as? String else { throw Unasked() }
        return text
    }
}

private extension FlutterError {
    convenience init(_ error: any Error) {
        let (code, details): (String, Any?) = switch error {
        case let KeyError.notMade(why): ("not_made", why)
        case let KeyError.keychain(status): ("keychain", Int(status))
        case KeyError.cancelled: ("cancelled", nil)
        case KeyError.facesChanged: ("faces_changed", nil)
        case KeyError.faceUnavailable: ("face_unavailable", nil)
        case is Unasked: ("unasked", nil)
        default: ("not_made", "\(error)")
        }
        self.init(code: code, message: nil, details: details)
    }
}
