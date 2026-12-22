import Foundation

/// Something the owner can do about what waits on them, and what's said when it didn't happen.
enum Act: Equatable, Sendable {
    case send, schedule, approve, sendBack, markDone, notNeeded, cantDo, waitOn, carryOn, tryAgain, skip, restart, run, putOff, bringBack, reopen, pullBack, takeBack

    var undone: String {
        switch self {
        case .send: "Not sent"
        case .schedule: "Not scheduled"
        case .approve: "Not approved"
        case .sendBack: "Not sent back"
        case .markDone: "Not marked done"
        case .notNeeded, .cantDo, .waitOn: "Not saved"
        case .carryOn: "Not continued"
        case .tryAgain: "Not started again"
        case .skip: "Not skipped"
        case .restart: "Not restarted"
        case .run: "Not run"
        case .putOff: "Not put off"
        case .bringBack: "Not brought back"
        case .reopen: "Not reopened"
        case .pullBack: "Not pulled back"
        case .takeBack: "Not changed"
        }
    }

    /// Asks for the very same thing again, by name.
    var again: String {
        switch self {
        case .send: "Send again"
        case .schedule: "Schedule again"
        case .approve: "Approve again"
        case .sendBack: "Send back again"
        case .markDone: "Mark done again"
        case .notNeeded, .cantDo, .waitOn: "Save again"
        case .carryOn: "Continue again"
        case .tryAgain: "Start again"
        case .skip: "Skip again"
        case .restart: "Restart again"
        case .run: "Run again"
        case .putOff: "Put off again"
        case .bringBack: "Bring back again"
        case .reopen: "Reopen again"
        case .pullBack: "Pull back again"
        case .takeBack: "Change again"
        }
    }
}

/// How something that waited on the owner ended.
struct Outcome: Equatable, Sendable {
    var words: String
    var tone: Tone
    /// What the goal's thread shows in its place.
    var segment: GoalThread.Segment
    /// The owner, or someone, dealt with it somewhere else.
    var isElsewhere = false
    /// The answer is on the Mac, and waits for work hours.
    var isHeld = false

    static let sent = Outcome(words: "Sent", tone: .working, segment: .running)
    static let approved = Outcome(words: "Approved", tone: .done, segment: .done)
    static let sentBack = Outcome(words: "Sent back with your note", tone: .working, segment: .running)
    static let done = Outcome(words: "Done", tone: .done, segment: .done)
    static let notNeeded = Outcome(words: "Not needed", tone: .done, segment: .done)
    static let continued = Outcome(words: "Running again", tone: .working, segment: .running)
    static let tryingAgain = Outcome(words: "Trying again", tone: .working, segment: .running)
    static let skipped = Outcome(words: "Carrying on without it", tone: .working, segment: .running)
    static let restarted = Outcome(words: "Restarted", tone: .working, segment: .running)
    static let putOff = Outcome(words: "Put off", tone: .idle, segment: .waiting)

    static func scheduled(_ time: String) -> Outcome { Outcome(words: "Goes out \(time)", tone: .idle, segment: .waiting, isHeld: true) }
    static func waiting(on who: String) -> Outcome { Outcome(words: "Waiting on \(who)", tone: .idle, segment: .waiting) }
    /// The usage limit may hold it: the Mac says until when.
    static func running(_ hint: String?) -> Outcome { Outcome(words: hint ?? "Running", tone: .working, segment: .running) }

    /// `how` is the Mac's sentence: "Answered on the Mac."
    static func elsewhere(_ how: String?, on mac: String, at time: Date = .now) -> Outcome {
        let how = (how ?? "It doesn’t need you now.").replacing(/\.$/, with: "").replacing("on the Mac", with: "on \(mac)").replacing("'", with: "’")
        let isDated = how.hasPrefix("Answered") || how.hasPrefix("Dealt with")
        return Outcome(words: isDated ? "\(how) at \(Lost.time(time, now: time))" : how, tone: .idle, segment: .running, isElsewhere: true)
    }
}

extension MacError {
    /// Why it didn't happen, for the owner. Nil when they called it off themselves.
    @MainActor func why(on mac: MacStore) -> String? {
        switch self {
        case .unreachable: Lost.item(on: mac.reading) ?? "Can’t reach \(mac.name)."
        case .lost: "\(mac.name) didn’t answer in time."
        case let .refused(refusal): refusal.text.isEmpty ? "\(mac.name) said no." : refusal.text
        case .pairAgain: "\(mac.name) no longer knows this iPhone."
        case .faceUnavailable: "Face ID isn’t on for Taskboard."
        case .locked: "This iPhone was locked."
        case .unreadable: "\(mac.name)’s answer can’t be read."
        case .faceCancelled, .cancelled: nil
        }
    }
}

/// One thing at a time asked of a Mac: on its way, or not done and ready to be asked again.
@MainActor @Observable
final class Deed {
    struct Failure: Equatable {
        var act: Act
        var why: String
        var words: String { "\(act.undone). \(why)" }
    }

    private(set) var doing: Act?
    private(set) var failure: Failure?
    @ObservationIgnored private var repeated: (@MainActor () async -> Void)?

    /// `caught` takes an error it has a better answer to than saying so.
    func ask<Value>(
        _ act: Act, _ action: Action<Value>, of mac: MacStore, caught: @escaping @MainActor (MacError) -> Bool = { _ in false },
        then: @escaping @MainActor (Value) -> Void
    ) async {
        guard doing == nil else { return }
        doing = act
        failure = nil
        // The same action, so a Mac that did it after all doesn't do it twice.
        repeated = { [weak self] in await self?.ask(act, action, of: mac, caught: caught, then: then) }
        do throws(MacError) {
            let value = try await mac.perform(action)
            doing = nil
            repeated = nil
            then(value)
        } catch {
            doing = nil
            guard !caught(error), let why = error.why(on: mac) else { return }
            failure = Failure(act: act, why: why)
            Haptic.refused.play()
        }
    }

    func again() async { await repeated?() }

    func forget() {
        failure = nil
        repeated = nil
    }
}
