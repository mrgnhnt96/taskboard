import Foundation

/// Sends a request to a Mac without Flutter: an answer from the lock screen has a few seconds in the background, too
/// short to count on starting it. It works from the list Dart saved and the keys in the keychain, and keeps nothing.
struct MacSender: Sendable {
    var macs: @Sendable () throws -> [SavedMac] = { try MacList.read() }
    var keys: any KeyStore = Keys.store
    var surroundings: any Surroundings = PhoneSurroundings()
    var pace = Pace()
    var wire: @Sendable (_ pin: String?) -> any Wire = { URLSessionWire(pin: $0) }

    func mac(_ id: String) throws(MacError) -> SavedMac {
        let all: [SavedMac]
        do { all = try macs() } catch { throw .locked }
        guard let mac = all.first(where: { $0.id == id }), !mac.removed else { throw .pairAgain }
        return mac
    }

    /// Finds the Mac and sends it. When the connection is lost before the Mac answers, the same bytes go once more: the
    /// Mac does one `request_id` once, so that only finds out what became of it.
    func send(_ call: Call, to mac: SavedMac) async throws(MacError) -> Data {
        let pair: KeyPair?
        do { pair = try keys.load(for: mac.id) } catch { throw .locked }
        guard let pair else { throw .pairAgain }
        let client = MacClient(mac: mac.id, phone: mac.phone.id, keys: pair, wire: wire(mac.cert))
        var onLocalNetwork = true
        for await isLocal in surroundings.changes() { onLocalNetwork = isLocal; break }
        let reach = reach(mac, client, onLocalNetwork)

        var address: URL?, hasMissed = false, wasLost = false
        while true {
            if address == nil {
                switch await reach.find() {
                case let .route(route): address = route.url
                // It may have arrived the first time.
                case let .unreachable(why): throw wasLost ? .lost : .unreachable(why)
                }
            }
            if Task.isCancelled { throw .cancelled }
            guard let to = address else { throw .cancelled }
            do {
                return try await client.send(call, to: to).body
            } catch {
                switch error {
                case .notSent where !hasMissed:
                    hasMissed = true
                    address = nil
                case .notSent:
                    throw wasLost ? .lost : .unreachable(Reach.reason(
                        onLocalNetwork: onLocalNetwork, isNear: mac.addresses.local.map(surroundings.isNear) ?? true,
                        hasAway: mac.addresses.away != nil, permission: true
                    ))
                case .mac(.lost) where !wasLost && !Task.isCancelled: wasLost = true
                case let .mac(error): throw error
                }
            }
        }
    }

    private func reach(_ mac: SavedMac, _ client: MacClient, _ onLocalNetwork: Bool) -> Reach {
        let look = Call(target: Target.mac, timeout: pace.answer)
        return Reach(
            mac: mac.id, cert: mac.cert, local: mac.addresses.local, away: mac.addresses.away, onLocalNetwork: onLocalNetwork,
            surroundings: surroundings, pace: pace,
            answers: { address in
                do throws(MacClient.Failure) {
                    _ = try await client.send(look, to: address)
                    return true
                } catch {
                    return if case .mac(.refused) = error { true } else { false }
                }
            }
        )
    }
}

extension Target {
    static let mac = path("phone", "mac")
}

extension Call {
    /// Answers a question. The body is made once, so sending the call again is the same answer.
    static func answer(_ reply: Reply, to pushed: Pushed, id: UUID = UUID()) -> Call? {
        guard let ref = pushed.ref else { return nil }
        let isPick: Bool, body: Answering
        if case let .option(place) = reply, pushed.ask?.picker == true {
            (isPick, body) = (true, Answering(for: pushed.key, requestId: id.uuidString.lowercased(), answers: [[place]]))
        } else {
            (isPick, body) = (
                false, Answering(for: pushed.key, requestId: id.uuidString.lowercased(), text: reply.words(pushed), when: "now")
            )
        }
        guard let data = try? JSONEncoder.phone.encode(body) else { return nil }
        return Call(
            method: "POST", target: Target.path("tasks", Target.number(ref), isPick ? "pick" : "answer"), body: data,
            headers: ["Content-Type": "application/json"]
        )
    }

    private struct Answering: Encodable {
        var `for`: String
        var requestId: String
        var text: String?
        var when: String?
        var answers: [[Int]]?
    }
}
