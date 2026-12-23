@preconcurrency import Flutter

/// What Dart does with notifications while the app is open: allowing them, the token, taking back what no longer waits,
/// the badge, and opening the one that was tapped.
@MainActor
final class AlertsChannel {
    private let channel: FlutterMethodChannel

    init(_ messenger: any FlutterBinaryMessenger, _ alerts: Alerts) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/alerts", binaryMessenger: messenger)
        channel.setMethodCallHandler { call, answer in
            let centre = alerts.centre
            switch call.method {
            case "permission": Task { answer(await centre.permission().word) }
            case "ask":
                Task {
                    await centre.ask()
                    answer(await centre.permission().word)
                }
            case "register":
                centre.register()
                answer(nil)
            case "delivered": Task { answer(await centre.delivered().map(\.told)) }
            case "remove":
                centre.remove(call.arguments as? [String] ?? [])
                answer(nil)
            case "count":
                alerts.count(call.arguments as? [String: Int] ?? [:])
                answer(nil)
            case "tapped": answer(alerts.takeTapped()?.told)
            default: answer(FlutterMethodNotImplemented)
            }
        }
        alerts.onTap = { [channel] in channel.invokeMethod("tapped", arguments: nil) }
    }

    /// Apple's name for this phone, as the Mac takes it.
    func took(_ token: Data) {
        channel.invokeMethod("token", arguments: token.map { String(format: "%02x", $0) }.joined())
    }
}

private extension AlertPermission {
    var word: String {
        switch self {
        case .unasked: "unasked"
        case .allowed: "allowed"
        case .refused: "refused"
        }
    }
}

private extension Alert {
    var told: [String: Any] {
        var told: [String: Any] = [
            "id": id, "title": title, "about": subtitle, "text": body, "mac": pushed.mac, "what": pushed.what.rawValue, "key": pushed.key,
            "in_needs": pushed.isInNeeds,
        ]
        told["ref"] = pushed.ref
        told["plan"] = pushed.plan
        return told
    }
}
