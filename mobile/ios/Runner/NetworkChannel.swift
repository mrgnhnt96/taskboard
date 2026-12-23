@preconcurrency import Flutter

/// Tells Dart when the network changes and where Bonjour finds a Mac.
@MainActor
final class NetworkChannel {
    private let surroundings: any Surroundings = PhoneSurroundings()
    private let channel: FlutterMethodChannel
    private var watching: Task<Void, Never>?
    private var looks: [Int: Task<Void, Never>] = [:]

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/network", binaryMessenger: messenger)
        channel.setMethodCallHandler { [weak self] call, answer in
            guard let self else { return answer(FlutterMethodNotImplemented) }
            let asked = call.arguments as? [String: Any] ?? [:]
            switch call.method {
            case "watch": watch()
            case "look":
                guard let look = asked["look"] as? Int, let mac = asked["mac"] as? String, let cert = asked["cert"] as? String else { break }
                self.look(look, for: mac, cert: cert)
            case "stop":
                guard let look = asked["look"] as? Int else { break }
                looks.removeValue(forKey: look)?.cancel()
            case "near":
                return answer((asked["address"] as? String).flatMap(URL.init(string:)).map(surroundings.isNear) ?? true)
            default: return answer(FlutterMethodNotImplemented)
            }
            answer(nil)
        }
    }

    /// Starting over says what the network is now, which is how a restarted Dart finds out. Its old looks stop.
    private func watch() {
        looks.values.forEach { $0.cancel() }
        looks = [:]
        watching?.cancel()
        watching = Task { [surroundings, channel] in
            for await isLocal in surroundings.changes() { channel.invokeMethod("changed", arguments: isLocal) }
        }
    }

    private func look(_ look: Int, for mac: String, cert: String) {
        looks[look]?.cancel()
        looks[look] = Task { [surroundings, channel] in
            for await seen in surroundings.look(for: mac, cert: cert) {
                guard !Task.isCancelled else { return }
                switch seen {
                case let .found(address): channel.invokeMethod("found", arguments: ["look": look, "address": address.absoluteString])
                case .denied: channel.invokeMethod("denied", arguments: ["look": look])
                }
            }
        }
    }
}
