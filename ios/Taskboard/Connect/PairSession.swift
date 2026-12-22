import Foundation
import Observation

/// Connects this phone to a Mac from the link in the code on its screen.
@MainActor @Observable
final class PairSession {
    enum Step: Equatable {
        case connecting
        /// Both screens show the same six digits, and the owner confirms them on the Mac.
        case confirm(check: String, until: Date)
        case paired(Mac)
        case failed(Problem)
    }

    enum Problem: Error, Equatable {
        case unreachable(Unreachable)
        /// The Mac's words for turning this phone down, or for a code that's no good.
        case refused(Refusal.Code, String)
        case declined(String), expired(String)
        /// The Mac shows other digits than it should: something is between it and the phone.
        case checkDiffers
        case faceCancelled, faceUnavailable
        case keys
        case lost
    }

    private(set) var step = Step.connecting
    let link: PairLink
    /// What to keep once it's paired.
    @ObservationIgnored private(set) var made: (saved: SavedMac, keys: KeyPair)?

    @ObservationIgnored private let phoneName: String
    @ObservationIgnored private let model: String
    @ObservationIgnored private let keyStore: any KeyStore
    @ObservationIgnored private let wire: any Wire
    @ObservationIgnored private let surroundings: any Surroundings
    @ObservationIgnored private let pace: Pace

    init(
        _ link: PairLink, phoneName: String, model: String, keyStore: any KeyStore = Keys.store, wire: (any Wire)? = nil,
        surroundings: any Surroundings = PhoneSurroundings(), pace: Pace = Pace()
    ) {
        self.link = link
        self.phoneName = phoneName
        self.model = model
        self.keyStore = keyStore
        self.wire = wire ?? URLSessionWire(pin: link.cert)
        self.surroundings = surroundings
        self.pace = pace
    }

    /// Runs until it's paired or failed. Cancel the task to stop.
    func run() async {
        do {
            step = .paired(try await pair())
        } catch let problem as Problem {
            step = .failed(problem)
        } catch {
            step = .failed(.lost)
        }
    }

    private func pair() async throws -> Mac {
        let keys: KeyPair
        do { keys = try keyStore.make() } catch { throw Problem.keys }
        let client = MacClient(mac: link.mac, phone: Signer.pairing, keys: keys, wire: wire)
        let call = Call(
            method: "POST", target: Target.path("phone", "pair"), body: try JSONEncoder.phone.encode(body(keys)), face: true,
            reason: "Make a key that only your face unlocks", headers: ["Content-Type": "application/json", "Accept": "text/event-stream"],
            timeout: pace.silence
        )
        // One prompt, however often the request has to be sent.
        let face = FaceCheck(call.reason)
        let check = CheckNumber.make(code: link.code, request: keys.request.publicKey, face: keys.face.publicKey)
        var address: URL?
        var until: Date?

        while true {
            try Task.checkCancellation()
            do {
                let answer: OpenAnswer
                if let known = address {
                    answer = try await client.open(call, at: known, face: face)
                } else {
                    (answer, address) = try await firstAnswer(client, call, face)
                }
                if let mac = try await listen(answer, check, keys, address, &until) { return mac }
            } catch let failure as MacClient.Failure {
                // Until the Mac asked its owner, a lost connection says nothing about whether the code still works.
                switch failure {
                case .notSent where until != nil, .mac(.lost) where until != nil: break
                case .notSent: address = nil
                case let .mac(error): throw problem(error)
                }
            }
            if let until, until < .now { throw Problem.expired("") }
            try await Task.sleep(for: pace.retries[0])
        }
    }

    /// Tries the link's address and then the Mac's service. iOS asks for permission on the first try, and until the
    /// owner allows it nothing connects, so this goes on for a while.
    private func firstAnswer(_ client: MacClient, _ call: Call, _ face: FaceCheck) async throws -> (OpenAnswer, URL) {
        let deadline = ContinuousClock.now + pace.pairing
        while true {
            do { return (try await client.open(call, at: link.url, face: face), link.url) } catch .notSent {}
            var denied = false
            if let cert = link.cert {
                switch await find(cert) {
                case let .found(url): do { return (try await client.open(call, at: url, face: face), url) } catch .notSent {}
                case .denied: denied = true
                case nil: break
                }
            }
            try Task.checkCancellation()
            guard ContinuousClock.now < deadline else { throw Problem.unreachable(denied ? .noPermission : .notFound) }
            try await Task.sleep(for: pace.retries[0])
        }
    }

    private func find(_ cert: String) async -> Look? {
        await withTaskGroup(of: Look?.self) { [surroundings, link, pace] group in
            group.addTask { await surroundings.look(for: link.mac, cert: cert).first { _ in true } }
            group.addTask {
                try? await Task.sleep(for: pace.look)
                return nil
            }
            defer { group.cancelAll() }
            return await group.next() ?? nil
        }
    }

    /// Nil when the connection dropped before the Mac's owner decided.
    private func listen(_ answer: OpenAnswer, _ check: String, _ keys: KeyPair, _ address: URL?, _ until: inout Date?) async throws -> Mac? {
        struct Waiting: Decodable { var check: String; var expiresAt: Date }
        struct Paired: Decodable { var phone: SavedMac.Phone; var mac: Mac }
        struct Refused: Decodable { var code: String; var error: String }

        var lines = EventLines()
        do {
            for try await piece in answer.bytes {
                for event in lines.read(piece) {
                    let data = Data(event.data.utf8)
                    switch event.event {
                    case "waiting":
                        let waiting = try JSONDecoder.phone.decode(Waiting.self, from: data)
                        guard waiting.check == check else { throw Problem.checkDiffers }
                        until = waiting.expiresAt
                        step = .confirm(check: check, until: waiting.expiresAt)
                    case "paired":
                        let paired = try JSONDecoder.phone.decode(Paired.self, from: data)
                        guard paired.mac.id == link.mac else { throw Problem.checkDiffers }
                        let addresses = MacLink.Addresses(
                            local: paired.mac.localUrl.flatMap { Address.local($0) } ?? address,
                            away: paired.mac.awayUrl.flatMap { Address.away($0) }
                        )
                        let saved = SavedMac(id: link.mac, name: paired.mac.name, phone: paired.phone, cert: link.cert, addresses: addresses)
                        made = (saved, keys)
                        return paired.mac
                    case "refused":
                        let refused = try JSONDecoder.phone.decode(Refused.self, from: data)
                        throw refused.code == "expired" ? Problem.expired(refused.error) : Problem.declined(refused.error)
                    default: break
                    }
                }
            }
        } catch let problem as Problem {
            throw problem
        } catch is DecodingError {
            throw Problem.lost
        } catch {}
        guard until != nil else { throw Problem.lost }
        return nil
    }

    private func problem(_ error: MacError) -> Problem {
        switch error {
        case let .refused(refusal): .refused(refusal.code, refusal.text)
        case let .unreachable(why): .unreachable(why)
        case .faceCancelled: .faceCancelled
        case .faceUnavailable: .faceUnavailable
        case .pairAgain, .locked: .keys
        case .lost, .unreadable, .cancelled: .lost
        }
    }

    private struct Body: Encodable {
        struct Key: Encodable {
            var type: KeyType
            var `public`: String
        }

        var code: String
        var name: String
        var model: String
        var requestKey: Key
        var faceKey: Key
    }

    private func body(_ keys: KeyPair) -> Body {
        Body(
            code: link.code, name: phoneName, model: model, requestKey: .init(type: keys.request.type, public: keys.request.publicKey),
            faceKey: .init(type: keys.face.type, public: keys.face.publicKey)
        )
    }
}
