import Foundation
import Synchronization

/// Signs requests to one Mac, sends them to the address it's given, and reads what comes back.
///
/// It sends a request a second time in two cases only: the Mac said the phone's clock is off, or that it needs
/// Face ID. Both mean the Mac didn't do it.
final class MacClient: Sendable {
    private struct State {
        /// How far the Mac's clock is ahead of this phone's, in milliseconds.
        var ahead: Int64 = 0
        /// The Mac asked to be left alone until then, and what it said.
        var quiet: (until: ContinuousClock.Instant, refusal: Refusal)?
    }

    let mac: String
    private let signer: Signer
    private let wire: any Wire
    private let state = Mutex(State())

    init(mac: String, phone: String, keys: KeyPair, wire: any Wire) {
        self.mac = mac
        self.wire = wire
        signer = Signer(mac: mac, phone: phone, keys: keys)
    }

    enum Failure: Error, Equatable {
        /// Nothing got to the Mac: another address may.
        case notSent
        case mac(MacError)
    }

    /// `face` is asked for a face when the call needs one. One that already passed isn't asked for again.
    func send(_ call: Call, to address: URL, face: FaceCheck? = nil) async throws(Failure) -> Answer {
        try await exchange(call, address, face) { [wire] request throws(WireError) in
            let answer = try await wire.send(request)
            return (answer, answer)
        }
    }

    func open(_ call: Call, at address: URL, face: FaceCheck? = nil) async throws(Failure) -> OpenAnswer {
        try await exchange(call, address, face) { [wire] request throws(WireError) in
            let open = try await wire.open(request)
            return (open, open.head)
        }
    }

    private func exchange<Got: Sendable>(
        _ call: Call, _ address: URL, _ face: FaceCheck?, _ send: @Sendable (URLRequest) async throws(WireError) -> (Got, Answer)
    ) async throws(Failure) -> Got {
        if let quiet = state.withLock({ $0.quiet }), quiet.until > .now { throw .mac(.refused(quiet.refusal)) }
        var call = call
        var fixedClock = false, addedFace = call.face
        while true {
            let request = try await signed(call, address, face)
            let got: Got, answer: Answer
            do {
                (got, answer) = try await send(request)
            } catch {
                switch error {
                case .notSent: throw .notSent
                case .lost: throw .mac(.lost)
                case .cancelled: throw .mac(.cancelled)
                }
            }
            guard answer.header("X-Taskboard-Mac") == mac else { throw .mac(.unreadable) }
            guard answer.status != 200 else { return got }

            let refusal = Refusal(answer)
            switch refusal.code {
            case .clock where !fixedClock && refusal.now != nil:
                fixedClock = true
                let ahead = refusal.now! - Int64(Date.now.timeIntervalSince1970 * 1000)
                state.withLock { $0.ahead = ahead }
            case .needsFaceId where !addedFace:
                addedFace = true
                call.face = true
            case .slowDown:
                let until = ContinuousClock.now + (refusal.wait ?? .seconds(60))
                state.withLock { $0.quiet = (until, refusal) }
                throw .mac(.refused(refusal))
            default: throw .mac(.refused(refusal))
            }
        }
    }

    private func signed(_ call: Call, _ address: URL, _ face: FaceCheck?) async throws(Failure) -> URLRequest {
        guard let url = address.appending(target: call.target) else { throw .mac(.unreadable) }
        var request = URLRequest(url: url, timeoutInterval: call.timeout)
        request.httpMethod = call.method
        request.httpBody = call.body
        call.headers.forEach { request.setValue($1, forHTTPHeaderField: $0) }
        do {
            var check: FaceCheck?
            if call.face {
                check = face ?? FaceCheck(call.reason)
                try await signer.keys.face.unlock(check!)
            }
            // Taken once the prompt is gone: it can stay up for longer than the Mac lets a request take.
            let stamp = Signer.Stamp.now(ahead: state.withLock { $0.ahead })
            let headers = try signer.headers(method: call.method, target: call.target, body: call.body, stamp: stamp, face: check)
            headers.forEach { request.setValue($1, forHTTPHeaderField: $0) }
        } catch {
            let why: MacError = switch error as? KeyError {
            case .cancelled: .faceCancelled
            case .facesChanged: .pairAgain
            case .faceUnavailable: .faceUnavailable
            default: .locked
            }
            throw .mac(why)
        }
        return request
    }
}
