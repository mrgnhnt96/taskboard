import Foundation

/// Why something asked of a Mac didn't happen, or may not have.
enum MacError: Error, Equatable {
    /// No address answered. Nothing was sent.
    case unreachable(Unreachable)
    /// The connection dropped after sending, so the Mac may have done it. Trying again with the same action is safe:
    /// the Mac does each `request_id` once.
    case lost
    case refused(Refusal)
    /// The owner closed the Face ID prompt.
    case faceCancelled
    /// This phone's keys for the Mac are gone, or its enrolled faces changed: pair again.
    case pairAgain
    /// Face ID is locked, or the owner doesn't let the app use it.
    case faceUnavailable
    /// The keys can't be read now, as while the phone is locked.
    case locked
    /// The answer came from another Mac, or can't be read.
    case unreadable
    case cancelled
}

/// Why a Mac can't be reached, as docs/PHONE-API.md tells them apart.
enum Unreachable: String, Codable, Sendable {
    /// The phone isn't on a local network, and the Mac has no Tailscale address.
    case away
    /// iOS doesn't let the app look on the local network.
    case noPermission = "no_permission"
    /// The Mac isn't on this network.
    case notFound = "not_found"
    /// Neither the local network nor Tailscale got an answer.
    case noAnswer = "no_answer"
}

/// The Mac said no.
struct Refusal: Error, Equatable, Sendable {
    enum Code: String, OpenWord {
        case badRequest = "bad_request", unsigned, unpaired, badSignature = "bad_signature", clock, replayed
        case needsFaceId = "needs_face_id", softwareKey = "software_key", badCode = "bad_code", notAllowed = "not_allowed"
        case notListed = "not_listed", notFound = "not_found", wrongMethod = "wrong_method"
        case alreadyHandled = "already_handled", backlogMatch = "backlog_match", requestIdReused = "request_id_reused", conflict
        case tooBig = "too_big", oldApp = "old_app", oldMac = "old_mac", slowDown = "slow_down", failed, unavailable
        /// Go by `status`.
        case unknown
    }

    struct Match: Codable, Equatable, Sendable {
        var ref: String
        var title: String
    }

    var status: Int
    var code: Code
    /// The Mac's own words, for the owner.
    var text: String
    var matches: [Match] = []
    /// How long to leave the Mac alone.
    var wait: Duration?
    /// The Mac's clock in milliseconds, when this phone's is off.
    var now: Int64?

    init(_ answer: Answer) {
        struct Body: Decodable {
            var error: String?
            var code: Code?
            var matches: [Match]?
            var now: Int64?
        }
        let body = try? JSONDecoder.phone.decode(Body.self, from: answer.body)
        status = answer.status
        code = body?.code ?? .unknown
        text = body?.error ?? ""
        matches = body?.matches ?? []
        now = body?.now
        wait = answer.header("Retry-After").flatMap { Int64($0) }.map { .seconds(max(0, $0)) }
    }
}
