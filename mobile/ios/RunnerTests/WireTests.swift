import Foundation
import Testing
@testable import Runner

/// The real connection, against a server with a certificate it made itself, as the Mac's is.
struct WireTests {
    private func request(_ server: Server) -> URLRequest {
        URLRequest(url: server.url.appending(target: "/tasks/api/phone/mac")!, timeoutInterval: 5)
    }

    @Test func thePinnedCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nX-Taskboard-Mac: mac_1\r\nContent-Length: 2\r\n\r\n{}") }
        let answer = try await URLSessionWire(pin: server.pin).send(request(server))
        #expect(answer.status == 200 && answer.header("x-taskboard-mac") == "mac_1" && answer.body == Data("{}".utf8))
    }

    /// Another certificate, however good its name and dates: nothing is sent to that server.
    @Test func anotherCertificate() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n") }
        for pin in [Pin.fingerprint(Data("another".utf8)), nil] {
            await #expect(throws: WireError.notSent) { try await URLSessionWire(pin: pin).send(request(server)) }
        }
        #expect(server.heard.isEmpty)
    }

    @Test func nobodyThere() async throws {
        let server = try await Server { _ in .hangUp }
        let request = request(server), wire = URLSessionWire(pin: server.pin)
        server.stop()
        try await Task.sleep(for: .milliseconds(100))
        await #expect(throws: WireError.notSent) { try await wire.send(request) }
    }

    /// The request got there and the answer didn't: it may have been done, and it isn't sent twice.
    @Test func hungUpOn() async throws {
        let server = try await Server { _ in .hangUp }
        var post = request(server)
        post.httpMethod = "POST"
        post.httpBody = Data("{}".utf8)
        await #expect(throws: WireError.lost) { try await URLSessionWire(pin: server.pin).send(post) }
        #expect(server.heard.count == 1)
    }

    @Test func noAnswer() async throws {
        let server = try await Server { _ in .nothing }
        var request = request(server)
        request.timeoutInterval = 0.5
        await #expect(throws: WireError.lost) { try await URLSessionWire(pin: server.pin).send(request) }
    }

    @Test func cancelled() async throws {
        let server = try await Server { _ in .nothing }
        let request = request(server), wire = URLSessionWire(pin: server.pin)
        let asking = Task { () -> WireError? in
            do throws(WireError) { _ = try await wire.send(request) } catch { return error }
            return nil
        }
        while server.heard.isEmpty { try await Task.sleep(for: .milliseconds(5)) }
        asking.cancel()
        #expect(await asking.value == .cancelled)
    }

    @Test func noRedirects() async throws {
        let server = try await Server { _ in .answer("HTTP/1.1 307 Temporary Redirect\r\nLocation: /elsewhere\r\nContent-Length: 0\r\n\r\n") }
        #expect(try await URLSessionWire(pin: server.pin).send(request(server)).status == 307)
        #expect(server.heard.count == 1)
    }
}
