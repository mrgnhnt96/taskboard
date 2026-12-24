@preconcurrency import Flutter
import UIKit

/// What Dart needs to know of the phone when it starts, and the folders it keeps files in.
@MainActor
final class PhoneChannel {
    private let channel: FlutterMethodChannel
    private let preview = FilePreview()

    init(_ messenger: any FlutterBinaryMessenger) {
        channel = FlutterMethodChannel(name: "com.mrgnhnt.taskboard/phone", binaryMessenger: messenger)
        channel.setMethodCallHandler { [preview] call, answer in
            if call.method == "open", let link = (call.arguments as? String).flatMap(URL.init(string:)) {
                return UIApplication.shared.open(link) { _ in answer(nil) }
            }
            if call.method == "show", let file = call.arguments as? [String: Any], let data = file["data"] as? FlutterStandardTypedData {
                let title = file["title"] as? String ?? "", mime = file["mime"] as? String ?? ""
                if !preview.show(data.data, title: title, mime: mime, closed: { answer(true) }) { answer(false) }
                return
            }
            guard call.method == "start" else { return answer(FlutterMethodNotImplemented) }
            var started: [String: Any] = ["name": UIDevice.current.name, "model": Self.model]
            for folder in Folder.allCases { started[folder.rawValue] = folder.ready().path }
            #if DEBUG && targetEnvironment(simulator)
            let process = ProcessInfo.processInfo
            // `slate connect` launches the app with an environment and no arguments.
            let standIn = process.environment["STAND_IN"].map { ["--stand-in"] + $0.split(separator: " ").map(String.init) }
            started["arguments"] = standIn ?? Array(process.arguments.dropFirst())
            started["fixtures"] = Bundle.main.url(forResource: "phone-api", withExtension: nil)?.path
            #endif
            answer(started)
        }
    }

    /// As in `iPhone18,1`.
    private static let model: String = {
        if let simulated = ProcessInfo.processInfo.environment["SIMULATOR_MODEL_IDENTIFIER"] { return simulated }
        var system = utsname()
        uname(&system)
        return withUnsafeBytes(of: system.machine) { String(decoding: $0.prefix { $0 != 0 }, as: UTF8.self) }
    }()
}

/// Where the app keeps its files. A new file has its folder's protection, so only what's shared can be read while the
/// phone is locked, and what's in a folder that isn't backed up isn't either.
enum Folder: String, CaseIterable {
    /// The list of Macs. Losing it means pairing again.
    case records
    /// What's been written and not sent. There's no other copy of it.
    case drafts
    /// What was last shown. iOS may clear it when space runs short.
    case copies
    /// An attached file, while it's shown.
    case opened
    /// What notifications show of each Mac. The extension reads it, also while the phone is locked.
    case shared

    var url: URL {
        switch self {
        case .records: .applicationSupportDirectory.appending(path: "Macs")
        case .drafts: .applicationSupportDirectory.appending(path: "Drafts")
        case .copies: .cachesDirectory.appending(path: "Macs")
        case .opened: .temporaryDirectory.appending(path: "Opened")
        case .shared: SharedFolder.url
        }
    }

    func ready() -> URL {
        var url = url
        let files = FileManager.default
        try? files.createDirectory(at: url, withIntermediateDirectories: true)
        let protection = self == .shared ? FileProtectionType.completeUntilFirstUserAuthentication : .complete
        try? files.setAttributes([.protectionKey: protection], ofItemAtPath: url.path)
        var values = URLResourceValues()
        values.isExcludedFromBackup = true
        try? url.setResourceValues(values)
        return url
    }
}
