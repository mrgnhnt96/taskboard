@preconcurrency import Flutter

/// Turns what the owner says into words for Dart, one form at a time.
@MainActor
final class ListenChannel {
    private let listener: any Listener = SpeechListener()
    private let channel: FlutterMethodChannel

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/listen", binaryMessenger: messenger)
        channel.setMethodCallHandler { [weak self] call, answer in
            guard let self else { return answer(FlutterMethodNotImplemented) }
            // What's heard says which recognition it's from, since Dart asks for a new one without waiting.
            let round = call.arguments as? Int ?? 0
            switch call.method {
            case "start": return start(round, answer)
            case "again":
                listener.again()
                channel.invokeMethod("again", arguments: round)
            case "stop": listener.stop()
            default: return answer(FlutterMethodNotImplemented)
            }
            answer(nil)
        }
    }

    /// Answers null once it listens, or why it can't.
    private func start(_ round: Int, _ answer: @escaping FlutterResult) {
        Task { [listener, channel] in
            channel.invokeMethod("again", arguments: round)
            do throws(ListenError) {
                try await listener.start { heard in
                    switch heard {
                    case let .words(words): channel.invokeMethod("words", arguments: words)
                    case let .level(level): channel.invokeMethod("level", arguments: level)
                    case .kept: channel.invokeMethod("kept", arguments: nil)
                    case .ended: channel.invokeMethod("ended", arguments: nil)
                    }
                }
                answer(nil)
            } catch {
                answer(error == .denied ? "denied" : "unavailable")
            }
        }
    }
}
