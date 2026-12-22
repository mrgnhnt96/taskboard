import Foundation
import Observation
import UIKit

/// Connecting a Mac, from what's needed to the Mac being there.
@MainActor @Observable
final class ConnectFlow {
    enum Step: Equatable {
        case start, scan
        case finding(String)
        /// The Mac asks its owner, and both screens show the same digits.
        case confirm(String, check: String)
        case done(String, needs: Int)
        case failed(Failure)
    }

    /// What went wrong, and what may help.
    struct Failure: Equatable {
        enum Way: Equatable { case scan, again, settings }

        var title: String
        var text: String
        /// The first is the one to try.
        var ways: [Way]
    }

    let macs: Macs
    /// There are Macs already, so this can be left at any step.
    let isAnother: Bool
    /// The Mac that was connected before and no longer knows this iPhone.
    let lapsed: String?
    /// Why the code in front of the camera is no good.
    private(set) var scanProblem: String?

    private var isScanning = false
    private var session: PairSession?
    /// The Mac was saved, or couldn't be.
    private var saved: Bool?
    @ObservationIgnored private var run: Task<Void, Never>?

    init(_ macs: Macs, again name: String? = nil) {
        self.macs = macs
        lapsed = name
        isAnother = !macs.all.isEmpty
    }

    var step: Step {
        guard let session else { return isScanning ? .scan : .start }
        let name = session.link.name
        switch session.step {
        case .connecting: return .finding(name)
        case let .confirm(check, _): return .confirm(name, check: check)
        case let .failed(problem): return .failed(Failure(problem, name))
        case let .paired(mac):
            return switch saved {
            case true: .done(mac.name, needs: mac.needs)
            case false: .failed(Failure(.keys, name))
            default: .finding(name)
            }
        }
    }

    func scan() {
        stop()
        session = nil
        scanProblem = nil
        isScanning = true
    }

    /// Back to where it started, when that's the only way to go.
    func cancel() {
        scan()
        isScanning = false
    }

    /// The camera sees the same code many times a second: only the first counts.
    @discardableResult
    func found(_ text: String) -> Bool {
        guard session == nil else { return false }
        do {
            let link = try PairLink(text)
            pair(link)
            return true
        } catch {
            isScanning = true
            scanProblem = switch error {
            case .notALink: "That isn’t the code from Taskboard on your Mac."
            case .newer: "That code is from a newer Taskboard. Update this app, then scan it again."
            case .refused: "That code doesn’t lead to a Mac on your network."
            }
            return false
        }
    }

    func again() {
        guard let link = session?.link else { return scan() }
        pair(link)
    }

    /// Stops asking the Mac. Its question goes away by itself.
    func stop() { run?.cancel() }

    private func pair(_ link: PairLink) {
        stop()
        saved = nil
        scanProblem = nil
        let world = macs.world
        let session = PairSession(
            link, phoneName: UIDevice.current.name, model: Self.model, keyStore: world.keys, wire: world.wire(link.cert),
            surroundings: world.surroundings, pace: world.pace
        )
        self.session = session
        run = Task { [weak self] in
            await session.run()
            guard let self, !Task.isCancelled, self.session === session, let made = session.made else { return }
            saved = (try? macs.add(made.saved, keys: made.keys)) != nil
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

extension ConnectFlow.Failure {
    init(_ problem: PairSession.Problem, _ mac: String) {
        switch problem {
        case .unreachable(.noPermission):
            self.init(
                title: "Local Network is off", text: "Taskboard needs it to find the Mac. In Settings, turn on Local Network for Taskboard.",
                ways: [.settings, .scan]
            )
        case .unreachable:
            self.init(
                title: "Can’t find \(mac)",
                text: "Put this iPhone on the same network as the Mac. Guest and office Wi-Fi can keep devices apart; if this one does, use another.",
                ways: [.again, .scan]
            )
        case .expired, .refused(.badCode, _):
            self.init(title: "That code has expired", text: "Show a new one on the Mac, in Settings, then Phones.", ways: [.scan])
        case .declined:
            self.init(title: "Not allowed on \(mac)", text: "Someone there chose not to let this iPhone in.", ways: [.scan])
        case let .refused(_, text):
            self.init(title: "\(mac) can’t connect", text: text, ways: [.scan])
        case .checkDiffers:
            self.init(
                title: "The numbers don’t match", text: "Something on this network may be in between. Connect on a network you trust.", ways: [.scan]
            )
        case .faceCancelled:
            self.init(title: "Face ID was cancelled", text: "It makes the key that only your face unlocks.", ways: [.again, .scan])
        case .faceUnavailable:
            self.init(title: "Face ID is off", text: "Taskboard needs it to start work on \(mac). In Settings, turn on Face ID for Taskboard.", ways: [.settings, .again])
        case .keys:
            self.init(title: "Couldn’t save the connection", text: "This iPhone couldn’t make or keep its keys.", ways: [.again])
        case .lost:
            self.init(title: "Lost connection to \(mac)", text: "It stopped before the Mac could let this iPhone in.", ways: [.again, .scan])
        }
    }
}
