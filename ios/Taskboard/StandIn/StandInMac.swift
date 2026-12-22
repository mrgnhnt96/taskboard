#if DEBUG && targetEnvironment(simulator)
import CryptoKit
import Foundation
import Synchronization

/// A Mac made of the contract's fixtures, for previews and tests. It checks requests the way the daemon does, answers
/// them from the fixtures, and has an event stream to say things on.
final class StandInMac: Wire {
    /// The Mac the fixtures are about.
    static let id = "mac_5dQ0hZ7rTqWc"
    static let phone = "ph_9sKd2LmXa0Qe"

    struct Settings {
        /// The addresses it answers at.
        var answersAt: Set<URL>
        /// Those that take a request and never say anything.
        var silentAt: Set<URL> = []
        /// How far its clock is ahead, in milliseconds.
        var ahead: Int64 = 0
        /// The clock itself, for fixtures signed at a set time.
        var now: Int64?
        var takesSoftwareKeys = true
        /// The oldest and newest API it speaks.
        var speaks = Signer.api...Signer.api
        var isPaired = true
        /// Answers these targets, whatever their query, with an error of this code.
        var refuses: [String: String] = [:]
        /// Says this for reads of these targets, in place of the fixtures. Those with a query first.
        var answers: [String: Data] = [:]
        /// When an answer for the morning goes out, in place of the fixtures' day.
        var heldUntil: String?
        /// What it has at `/tasks/files`, by target, and how long one takes to come.
        var files: [String: Answer] = [:]
        var fileTakes = Duration.zero
        /// Does what's asked and then drops the connection.
        var losesAnswers = false
        /// The text a new stream starts with. Nil: `hello`, then what was missed.
        var opening: String?
        /// The code its pairing screen shows.
        var code: String?
        /// The six digits it shows while pairing, when they aren't the right ones.
        var check: String?
        var codeLasts: TimeInterval = 120
        /// Its owner says yes to any phone, a second later.
        var saysYes = false
    }

    struct Asked: Equatable, Sendable {
        var method: String
        var target: String
        var address: URL
        var headers: [String: String]
        var body: Data?
        var face: Bool
    }

    private struct State {
        var settings: Settings
        var asked: [Asked] = []
        var nonces: Set<String> = []
        var said: [(id: String, text: String)] = []
        var count = 0
        var stream: AsyncThrowingStream<Data, any Error>.Continuation?
        var pairing: AsyncThrowingStream<Data, any Error>.Continuation?
    }

    let id: String
    let name: String
    private let keys: (type: KeyType, request: String, face: String)
    private let state: Mutex<State>

    init(id: String = StandInMac.id, name: String = "Studio", keys: KeyPair = StandInKeys.pair, answersAt: Set<URL> = [local, away]) {
        self.id = id
        self.name = name
        self.keys = (keys.request.type, keys.request.publicKey, keys.face.publicKey)
        state = Mutex(State(settings: Settings(answersAt: answersAt)))
    }

    static let local = URL(string: "https://192.168.1.20:8443")!
    static let away = URL(string: "https://studio.tail1234.ts.net:8443")!

    func set(_ change: (inout sending Settings) -> Void) { state.withLock { change(&$0.settings) } }
    /// Every request that got to it.
    var asked: [Asked] { state.withLock { $0.asked } }

    // MARK: - The stream

    /// Says something on the stream, and keeps it for a phone that isn't listening now.
    func say(_ event: String, _ data: String) {
        state.withLock { state in
            state.count += 1
            let id = "stand-in-\(state.count)"
            let text = "id: \(id)\nevent: \(event)\ndata: \(mine(data))\n\n"
            state.said.append((id, text))
            state.stream?.yield(Data(text.utf8))
        }
    }

    /// Drops the stream, as a lost connection does.
    func drop() {
        state.withLock { state in
            state.stream?.finish(throwing: WireError.lost)
            state.stream = nil
        }
    }

    /// Restarts it: the ids it gave out mean nothing any more.
    func restart() {
        drop()
        state.withLock { $0.said = [] }
    }

    private func greeting(_ last: String?, _ state: borrowing State) -> String {
        if let opening = state.settings.opening { return mine(opening) }
        let mac = state.settings.answers[Target.base + "/phone/mac"] ?? answer("/phone/mac")
        let hello = "event: hello\ndata: {\"mac\":\(mine(String(decoding: mac, as: UTF8.self)))}\n\n"
        guard let last else { return hello }
        guard let place = state.said.firstIndex(where: { $0.id == last }) else { return hello + "event: reset\ndata: {}\n\n" }
        return hello + state.said[(place + 1)...].map(\.text).joined()
    }

    // MARK: - Pairing

    /// What its owner presses while a phone waits to be paired. `error` turns the phone down.
    func decide(_ error: (code: String, text: String)? = nil) {
        let answer = if let error {
            "event: refused\ndata: {\"code\":\"\(error.code)\",\"error\":\"\(error.text)\"}\n\n"
        } else {
            "event: paired\ndata: {\"phone\":{\"id\":\"\(Self.phone)\",\"name\":\"Alex's iPhone\"},\"mac\":\(mine(String(decoding: answer("/phone/mac"), as: UTF8.self)))}\n\n"
        }
        state.withLock { state in
            state.pairing?.yield(Data(answer.utf8))
            state.pairing?.finish()
            state.pairing = nil
        }
    }

    /// Drops the connection of the phone that waits.
    func dropPairing() {
        state.withLock { state in
            state.pairing?.finish(throwing: WireError.lost)
            state.pairing = nil
        }
    }

    var isAskedToPair: Bool { state.withLock { $0.pairing != nil } }

    private struct PairRequest: Decodable {
        struct Key: Decodable { var `public`: String }
        var code: String
        var requestKey: Key
        var faceKey: Key
    }

    private func pair(_ asked: Asked, _ settings: Settings) -> Answer {
        guard let body = asked.body.flatMap({ try? JSONDecoder.phone.decode(PairRequest.self, from: $0) }) else { return refusal("bad_request") }
        guard let stamp = stamp(asked), holds("X-Phone-Signature", body.requestKey.public, asked, stamp),
              holds("X-Phone-Face-Signature", body.faceKey.public, asked, stamp, face: true)
        else { return refusal("bad_signature") }
        guard body.code == settings.code else { return refusal("bad_code") }
        let check = settings.check ?? CheckNumber.make(code: body.code, request: body.requestKey.public, face: body.faceKey.public)
        let until = Date.now.addingTimeInterval(settings.codeLasts).formatted(.iso8601)
        let waiting = "event: waiting\ndata: {\"pairing\":\"p_1\",\"check\":\"\(check)\",\"expires_at\":\"\(until)\"}\n\n"
        return Answer(status: 200, headers: ["Content-Type": "text/event-stream"], body: Data(waiting.utf8))
    }

    // MARK: - Wire

    func open(_ request: URLRequest) async throws(WireError) -> OpenAnswer {
        let head = try await send(request)
        guard head.status == 200 else { return OpenAnswer(head: head, bytes: .init { $0.finish() }) }
        let (bytes, more) = AsyncThrowingStream.makeStream(of: Data.self)
        if !head.body.isEmpty {
            more.yield(head.body)
            state.withLock { $0.pairing = more }
            if state.withLock({ $0.settings.saysYes }) {
                Task {
                    try? await Task.sleep(for: .seconds(1))
                    decide()
                }
            }
            return OpenAnswer(head: Answer(status: 200, headers: head.headers, body: Data()), bytes: bytes)
        }
        let old = state.withLock { state in
            defer { state.stream = more }
            // In the same go, so nothing said meanwhile is lost or comes twice.
            more.yield(Data(greeting(request.value(forHTTPHeaderField: "Last-Event-ID"), state).utf8))
            return state.stream
        }
        // The old stream closes before the new one answers, as it can on a network.
        if let old {
            old.finish()
            try? await Task.sleep(for: .milliseconds(5))
        }
        return OpenAnswer(head: head, bytes: bytes)
    }

    func send(_ request: URLRequest) async throws(WireError) -> Answer {
        let url = request.url!, settings = state.withLock { $0.settings }
        let parts = URLComponents(url: url, resolvingAgainstBaseURL: false)!
        let target = parts.percentEncodedPath + (parts.percentEncodedQuery.map { "?\($0)" } ?? "")
        let address = URL(string: String(url.absoluteString.dropLast(target.count)))!
        if settings.silentAt.contains(address) {
            try? await Task.sleep(for: .seconds(request.timeoutInterval))
            throw Task.isCancelled ? .cancelled : .notSent
        }
        guard settings.answersAt.contains(address) else { throw .notSent }
        let headers = request.allHTTPHeaderFields ?? [:]
        let asked = Asked(
            method: request.httpMethod ?? "GET", target: target, address: address, headers: headers, body: request.httpBody,
            face: headers["X-Phone-Face-Signature"] != nil
        )
        let answer = handle(asked, settings), isFile = settings.files[target] != nil
        if isFile, (try? await Task.sleep(for: settings.fileTakes)) == nil { throw .cancelled }
        if settings.losesAnswers { throw .lost }
        return Answer(
            status: answer.status, headers: answer.headers.merging(["X-Taskboard-Mac": id]) { _, mac in mac },
            body: isFile ? answer.body : Data(mine(String(decoding: answer.body, as: UTF8.self)).utf8)
        )
    }

    /// Says yes or no in the order docs/PHONE-API.md's "How the daemon checks a request" has.
    private func handle(_ asked: Asked, _ settings: Settings) -> Answer {
        state.withLock { $0.asked.append(asked) }
        let path = String(asked.target.prefix { $0 != "?" })
        if path == Target.path("phone", "pair") { return pair(asked, settings) }
        let listed = Fixtures.routes.filter { $0.takes(path) }
        guard !listed.isEmpty else { return refusal("not_listed") }
        guard let route = listed.first(where: { $0.method == asked.method }) else { return refusal("wrong_method") }
        guard let api = asked.headers["X-Phone-Api"].flatMap({ Int($0) }) else { return refusal("unsigned") }
        guard settings.speaks.contains(api) else { return refusal(api < settings.speaks.lowerBound ? "old_app" : "old_mac") }

        guard let phone = asked.headers["X-Phone-Id"], let stamp = stamp(asked), asked.headers["X-Phone-Signature"] != nil else {
            return refusal("unsigned")
        }
        guard settings.isPaired, phone == Self.phone else { return refusal("unpaired") }
        guard settings.takesSoftwareKeys || keys.type == .secureEnclave else { return refusal("software_key") }
        guard holds("X-Phone-Signature", keys.request, asked, stamp) else { return refusal("bad_signature") }
        let now = settings.now ?? Int64(Date.now.timeIntervalSince1970 * 1000) + settings.ahead
        guard abs(now - stamp.time) <= 60_000 else { return clock(now) }
        guard state.withLock({ $0.nonces.insert(stamp.nonce).inserted }) else { return refusal("replayed") }

        let query = Self.query(asked.target).map(\.name)
        let body = asked.body.flatMap { try? JSONSerialization.jsonObject(with: $0) as? [String: Any] } ?? [:]
        let given = Set(query + body.keys)
        guard given.isSubset(of: (route.query ?? []) + (route.body ?? [])), given.isSuperset(of: route.required) else {
            return refusal("bad_request")
        }
        let exchange = route.method == "GET" ? told(settings, route, asked.target) ?? read(route, asked.target) : action(route, asked)
        let needsFace = route.face == "yes" || route.face == "depends" && exchange?.face != false
        if asked.face {
            guard holds("X-Phone-Face-Signature", keys.face, asked, stamp, face: true) else { return refusal("needs_face_id") }
        } else if needsFace {
            return refusal("needs_face_id")
        }
        if let code = settings.refuses[path] { return refusal(code) }
        if route.path == "/phone/events" { return Answer(status: 200, headers: ["Content-Type": "text/event-stream"], body: Data()) }
        if let file = settings.files[path] { return file }
        guard let exchange else { return refusal("not_found") }
        return Answer(status: exchange.status, headers: ["Content-Type": "application/json"], body: exchange.answer)
    }

    private func stamp(_ asked: Asked) -> Signer.Stamp? {
        guard let time = asked.headers["X-Phone-Time"].flatMap({ Int64($0) }), let nonce = asked.headers["X-Phone-Nonce"],
              Data(base64url: nonce)?.count == 16
        else { return nil }
        return Signer.Stamp(time: time, nonce: nonce)
    }

    private func holds(_ header: String, _ key: String, _ asked: Asked, _ stamp: Signer.Stamp, face: Bool = false) -> Bool {
        guard let signature = asked.headers[header].flatMap({ Data(base64url: $0) }), let point = Data(base64url: key),
              let key = try? P256.Signing.PublicKey(x963Representation: point),
              let signature = try? P256.Signing.ECDSASignature(rawRepresentation: signature)
        else { return false }
        let signer = Signer(mac: id, phone: asked.headers["X-Phone-Id"] ?? "", keys: StandInKeys.pair)
        let lines = signer.lines(method: asked.method, target: asked.target, body: asked.body, stamp: stamp, face: face)
        return key.isValidSignature(signature, for: Data(lines.utf8))
    }

    // MARK: - Answers

    private func told(_ settings: Settings, _ route: Fixtures.Route, _ target: String) -> Fixtures.Exchange? {
        let path = String(target.prefix { $0 != "?" }), asked = Set(Self.query(target))
        let closer = settings.answers.first { $0.key != path && $0.key.prefix { $0 != "?" } == path && asked.isSuperset(of: Self.query($0.key)) }
        return (closer?.value ?? settings.answers[path]).map {
            .init(route: route.path, target: target, status: 200, answer: Self.only(Self.state(target), of: $0))
        }
    }

    /// Changes fields of what a read's fixture says.
    func say(at path: String, _ change: (inout [String: Any]) -> Void) {
        let target = Target.base + path, now = state.withLock { $0.settings.answers[target] } ?? Fixtures.reads.first { $0.target.prefix { $0 != "?" } == target }!.answer
        var fields = try! JSONSerialization.jsonObject(with: now) as! [String: Any]
        change(&fields)
        let data = Fixtures.json(fields)
        set { $0.answers[target] = data }
    }

    /// The fixture asked for the same way, or as near as they have. A list they don't have is empty.
    private func read(_ route: Fixtures.Route, _ target: String) -> Fixtures.Exchange? {
        let path = target.prefix { $0 != "?" }, all = Fixtures.reads.filter { $0.target.prefix { $0 != "?" } == path }
        func query(_ target: String, without names: Set<String>) -> [URLQueryItem] {
            Self.query(target).filter { !names.contains($0.name) }.sorted { $0.name < $1.name }
        }
        for names in [["limit"], ["limit", "project"]] as [Set<String>] {
            if let same = all.first(where: { query($0.target, without: names) == query(target, without: names) }) { return same }
        }
        if route.path == "/search" { return .init(route: route.path, target: target, status: 200, answer: Data(#"{"project":null,"hits":[]}"#.utf8)) }
        guard route.query?.contains("cursor") == true else { return all.first }
        if route.path == "/phone/ideas", var ideas = all.first {
            ideas.answer = Self.only(Self.state(target), of: ideas.answer)
            return ideas
        }
        return .init(route: route.path, target: target, status: 200, answer: Data(#"{"items":[],"total":0,"next":null}"#.utf8))
    }

    private static func state(_ target: String) -> String? { query(target).first { $0.name == "state" }?.value }

    /// A list with only what's in a state.
    private static func only(_ state: String?, of list: Data) -> Data {
        guard let state, var fields = try? JSONSerialization.jsonObject(with: list) as? [String: Any], let items = fields["items"] as? [[String: Any]] else { return list }
        let some = items.filter { $0["state"] as? String == state }
        fields["items"] = some
        fields["total"] = some.count
        return Fixtures.json(fields)
    }

    private func action(_ route: Fixtures.Route, _ asked: Asked) -> Fixtures.Exchange? {
        let all = Fixtures.actions.filter { $0.route == route.path }, body = asked.body.map(Fixtures.withoutId)
        if let until = state.withLock({ $0.settings.heldUntil }), let body = asked.body.flatMap({ try? JSONSerialization.jsonObject(with: $0) as? [String: Any] }),
           body["when"] as? String == "morning" {
            return .init(route: route.path, target: asked.target, status: 200, answer: Fixtures.json(["ok": true, "held_until": until]))
        }
        return all.first { $0.target == asked.target && $0.body == body } ?? all.first { $0.status == 200 && $0.face == asked.face }
    }

    private func answer(_ route: String) -> Data { Fixtures.reads.first { $0.route == route }!.answer }
    private func refusal(_ code: String) -> Answer { Fixtures.errors[code]! }

    private func clock(_ now: Int64) -> Answer {
        Answer(status: 401, headers: [:], body: Fixtures.json(["error": "The clocks are more than a minute apart.", "code": "clock", "now": now]))
    }

    private static func query(_ target: String) -> [URLQueryItem] { URLComponents(string: target)?.queryItems ?? [] }

    /// The fixtures are all about one Mac. Another stand-in says the same under its own id and name.
    private func mine(_ text: String) -> String {
        guard id != Self.id else { return text }
        return text.replacingOccurrences(of: Self.id, with: id).replacingOccurrences(of: "\"name\":\"Studio\"", with: "\"name\":\"\(name)\"")
    }
}

/// The fixtures' own keys. They guard nothing.
struct StandInKeys: KeyStore {
    static let pair: KeyPair = {
        let keys = Fixtures.object("signing")["keys"] as! [String: [String: String]]
        func key(_ name: String) -> SoftwareKey {
            SoftwareKey(key: try! .init(rawRepresentation: Data(base64url: keys[name]!["private"]!)!), asksForFace: false)
        }
        return KeyPair(request: key("request"), face: key("face"))
    }()

    func make() throws -> KeyPair { Self.pair }
    func keep(_: KeyPair, for _: String) throws {}
    func load(for _: String) throws -> KeyPair? { Self.pair }
    func forget(_: String) {}
}

/// A network to move about in.
final class StandInSurroundings: Surroundings {
    private struct State {
        var onLocalNetwork: Bool
        var isNear = true
        var look: [String: Look]
        var listeners: [UUID: AsyncStream<Bool>.Continuation] = [:]
        var lookers: [UUID: (mac: String, more: AsyncStream<Look>.Continuation)] = [:]
    }

    private let state: Mutex<State>

    /// `look` is what Bonjour finds of each Mac.
    init(onLocalNetwork: Bool = true, look: [String: Look] = [:]) { state = Mutex(State(onLocalNetwork: onLocalNetwork, look: look)) }

    /// Moves to another network, which the app is told of.
    func move(onLocalNetwork: Bool, isNear: Bool = true) {
        state.withLock { state in
            state.onLocalNetwork = onLocalNetwork
            state.isNear = isNear
            state.listeners.values.forEach { $0.yield(onLocalNetwork) }
        }
    }

    func show(_ look: Look?, of mac: String) {
        state.withLock { state in
            state.look[mac] = look
            if let look { state.lookers.values.filter { $0.mac == mac }.forEach { $0.more.yield(look) } }
        }
    }

    func isNear(_: URL) -> Bool { state.withLock { $0.isNear } }

    func changes() -> AsyncStream<Bool> {
        let (stream, more) = AsyncStream.makeStream(of: Bool.self), id = UUID()
        more.onTermination = { [weak self] _ in _ = self?.state.withLock { $0.listeners.removeValue(forKey: id) } }
        state.withLock { state in
            state.listeners[id] = more
            more.yield(state.onLocalNetwork)
        }
        return stream
    }

    func look(for mac: String, cert _: String) -> AsyncStream<Look> {
        let (stream, more) = AsyncStream.makeStream(of: Look.self), id = UUID()
        more.onTermination = { [weak self] _ in _ = self?.state.withLock { $0.lookers.removeValue(forKey: id) } }
        state.withLock { state in
            state.lookers[id] = (mac, more)
            if let look = state.look[mac] { more.yield(look) }
        }
        return stream
    }
}

extension World {
    /// Stand-in Macs on a stand-in network. Nothing is written outside a folder of its own.
    static func standIn(_ macs: [StandInMac], surroundings: StandInSurroundings = StandInSurroundings(), pace: Pace = Pace()) -> World {
        let folder = URL.temporaryDirectory.appending(path: "stand-in-\(UUID().uuidString)")
        return World(
            keys: StandInKeys(), surroundings: surroundings, wire: { cert in macs.first { $0.cert == cert } ?? macs[0] },
            records: Files(folder: folder.appending(path: "records")), copies: Files(folder: folder.appending(path: "copies")),
            opened: Files(folder: folder.appending(path: "opened")), pace: pace
        )
    }
}

extension StandInMac {
    /// Tells its wire apart from another stand-in's.
    var cert: String { Pin.fingerprint(Data(id.utf8)) }

    var record: SavedMac {
        SavedMac(
            id: id, name: name, phone: .init(id: Self.phone, name: "Alex's iPhone"), cert: cert,
            addresses: .init(local: Self.local, away: Self.away)
        )
    }
}

extension Macs {
    /// For previews: Macs that are there, connected, with the fixtures' goals and tasks.
    static func standIn(_ macs: [StandInMac] = [StandInMac(), StandInMac(id: "mac_Jt4kVb2NxE8s", name: "Laptop")]) -> Macs {
        let all = Macs(world: .standIn(macs))
        for mac in macs { _ = try? all.add(mac.record, keys: StandInKeys.pair) }
        all.foreground()
        return all
    }
}

#endif
