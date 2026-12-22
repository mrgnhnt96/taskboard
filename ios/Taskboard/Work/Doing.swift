import Foundation
import Observation

/// What the owner asked a Mac to do, in the words for when it didn't happen.
enum WorkAct: Equatable {
    case run, start, setTime, dropTime, pause, resume, stop, stopAll, tryAgain, restart, carryOn, anyway, promote, drop, reopen, open

    /// What didn't happen, how to ask again, and what it's called when somebody else was first.
    var words: (failed: String, again: String, already: String) {
        switch self {
        case .run: ("Not started", "Run again", "started")
        case .start, .promote: ("Not started", "Start again", "started")
        case .setTime: ("Start time not set", "Set it again", "started")
        case .dropTime: ("Start time not removed", "Remove it again", "started")
        case .pause: ("Not paused", "Pause again", "paused")
        case .resume: ("Not resumed", "Resume again", "resumed")
        case .stop: ("Not stopped", "Stop again", "stopped")
        case .stopAll: ("Not stopped", "Stop all again", "stopped")
        case .tryAgain: ("Not started again", "Start again", "started again")
        case .restart: ("Not restarted", "Restart again", "restarted")
        case .carryOn: ("Not continued", "Continue again", "continued")
        case .anyway: ("Not started early", "Run now again", "started")
        case .drop: ("Not dropped", "Drop again", "dropped")
        case .reopen: ("Not reopened", "Reopen again", "reopened")
        case .open: ("Not opened", "Open again", "opened")
        }
    }
}

/// Does one thing at a time for a page or a row, and says when it didn't happen. Nothing is kept to send later.
@MainActor @Observable
final class Doing {
    struct Trouble: Equatable {
        var words: String
        /// How to ask again. Nil when there's nothing left to ask.
        var again: String?
    }

    private(set) var now: WorkAct?
    private(set) var trouble: Trouble?
    @ObservationIgnored private var retry: (() -> Void)?
    var isBusy: Bool { now != nil }

    /// `make` is called again for another try, except after a lost answer: the Mac does the same request once.
    func perform<Value: Sendable>(
        _ act: WorkAct, on mac: MacStore, _ make: @escaping @MainActor () -> Action<Value>, then: @escaping @MainActor (Value) -> Void = { _ in }
    ) {
        send(act, make(), on: mac, make, then)
    }

    private func send<Value: Sendable>(
        _ act: WorkAct, _ action: Action<Value>, on mac: MacStore, _ make: @escaping @MainActor () -> Action<Value>,
        _ then: @escaping @MainActor (Value) -> Void
    ) {
        guard now == nil else { return }
        now = act
        trouble = nil
        Haptic.press.play()
        Task {
            do throws(MacError) {
                let value = try await mac.perform(action)
                now = nil
                Haptic.sent.play()
                then(value)
            } catch {
                now = nil
                trouble = Self.trouble(act, error, on: mac)
                if trouble != nil { Haptic.refused.play() }
                offerAgain { $0.send(act, error == .lost ? action : make(), on: mac, make, then) }
            }
        }
    }

    private func offerAgain(_ ask: @escaping @MainActor (Doing) -> Void) { retry = { [weak self] in if let self { ask(self) } } }

    func again() { retry?() }

    /// What it was about has changed, so what was said of it may no longer be so.
    func moved() { if trouble?.again != nil { trouble = nil } }

    /// Nil when the owner closed the Face ID prompt: they know.
    static func trouble(_ act: WorkAct, _ error: MacError, on mac: MacStore) -> Trouble? {
        let words = act.words
        switch error {
        case let .refused(refusal) where refusal.code == .alreadyHandled: return Trouble(words: "Already \(words.already) on \(mac.name).")
        case let .refused(refusal) where refusal.code == .conflict && !refusal.text.isEmpty: return Trouble(words: refusal.text)
        case let .refused(refusal) where [.notFound, .notListed].contains(refusal.code):
            return Trouble(words: "\(words.failed). It’s no longer on \(mac.name).")
        default:
            guard let why = error.why(on: mac) else { return nil }
            return Trouble(words: "\(words.failed). \(why)", again: error == .pairAgain ? nil : words.again)
        }
    }
}
