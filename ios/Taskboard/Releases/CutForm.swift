import Foundation
import Observation

/// A release being set up. It's kept while the owner looks elsewhere, until it's cut or the project's last release changes.
@MainActor @Observable
final class CutForm {
    enum Trouble: Equatable {
        case noName, taken(String), noGoal

        var words: String {
            switch self {
            case .noName: "Give it a name."
            case let .taken(name): "\(name) is already out. Pick another name."
            case .noGoal: "Choose a goal to wait for."
            }
        }
    }

    let route: CutRoute
    var name: String { didSet { if trouble != .noGoal { trouble = nil } } }
    var notes: String
    /// It's cut once the chosen goals finish, not now.
    var waits = false { didSet { if trouble == .noGoal { trouble = nil } } }
    private(set) var goals: [String] = []
    private(set) var trouble: Trouble?
    /// Why the Mac didn't take it.
    private(set) var failure: String?
    private(set) var isSending = false

    fileprivate let basis: String?
    /// What was sent without an answer. Sent again as it was, the Mac cuts it only once.
    @ObservationIgnored private var unanswered: (request: Request, action: Action<Done>)?

    private struct Request: Equatable {
        var name: String, notes: String?, when: CutWhen
    }

    fileprivate init(_ route: CutRoute, _ releases: Releases?) {
        self.route = route
        name = route.again?.name ?? releases?.nextName ?? ""
        notes = route.again?.notes ?? ""
        basis = Self.basis(releases)
    }

    fileprivate static func basis(_ releases: Releases?) -> String? { releases?.releases?.first?.ref }

    func choose(_ goal: String) {
        if goals.contains(goal) { goals.removeAll { $0 == goal } } else { goals.append(goal) }
        if trouble == .noGoal { trouble = nil }
    }

    /// Lets go of goals that finished meanwhile.
    func keep(_ running: Set<String>) { goals.removeAll { !running.contains($0) } }

    private var trimmed: String { name.trimmingCharacters(in: .whitespacesAndNewlines) }

    var verb: String {
        if waits { return goals.count > 1 ? "Cut it when they finish" : "Cut it when it finishes" }
        return trimmed.isEmpty ? "Cut it" : "Cut \(trimmed)"
    }

    func check(_ releases: Releases?) -> Trouble? {
        if trimmed.isEmpty { return .noName }
        let isOut = releases?.releases?.contains {
            guard $0.name == trimmed else { return false }
            return $0.failedAt == nil
        }
        if isOut == true { return .taken(trimmed) }
        return waits && goals.isEmpty ? .noGoal : nil
    }

    /// The name the Mac took, or nil when it wasn't cut.
    func cut(on store: MacStore, _ releases: Releases?) async -> String? {
        guard !isSending else { return nil }
        failure = nil
        trouble = check(releases)
        guard trouble == nil else {
            Haptic.refused.play()
            return nil
        }
        let notes = notes.trimmingCharacters(in: .whitespacesAndNewlines)
        let request = Request(name: trimmed, notes: notes.isEmpty ? nil : notes, when: waits ? .after(goals) : .now)
        let action = unanswered.flatMap { $0.request == request ? $0.action : nil }
            ?? .cutRelease(request.name, project: route.project, notes: request.notes, request.when)
        isSending = true
        defer { isSending = false }
        do throws(MacError) {
            _ = try await store.perform(action)
            unanswered = nil
            Haptic.sent.play()
            return request.name
        } catch {
            unanswered = error == .lost ? (request, action) : nil
            guard let why = error.words(on: store.name) else { return nil }
            failure = "Not \(waits ? "set" : "cut"). \(why)"
            Haptic.refused.play()
            return nil
        }
    }
}

/// Every release that's being set up.
@MainActor
final class CutForms {
    private var forms: [CutRoute: CutForm] = [:]

    func form(_ route: CutRoute, _ releases: Releases?) -> CutForm {
        if let form = forms[route], releases == nil || form.basis == CutForm.basis(releases) { return form }
        let form = CutForm(route, releases)
        forms[route] = form
        return form
    }

    func drop(_ route: CutRoute) { forms[route] = nil }
}

extension MacError {
    /// What happened, for the owner. Nil when they called it off themselves.
    func words(on mac: String) -> String? {
        switch self {
        case .faceCancelled, .cancelled: nil
        case .lost: "\(mac) didn’t answer in time."
        case .unreachable(.away): "You’re away from \(mac)’s network."
        case .unreachable(.noPermission): "Local Network is off for Taskboard."
        case .unreachable: "Can’t reach \(mac)."
        case let .refused(refusal): refusal.text.isEmpty ? "\(mac) didn’t take it." : refusal.text
        case .faceUnavailable: "Face ID is off or locked for Taskboard."
        case .pairAgain: "\(mac) has to be connected again."
        case .locked: "Unlock this iPhone first."
        case .unreadable: "\(mac)’s answer can’t be read."
        }
    }
}
