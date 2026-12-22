import Foundation
import Testing
@testable import Taskboard

@MainActor
struct ConnectFlowTests {
    private let mac = StandInMac()
    private var link: String {
        "taskboard-pair://v1?mac=\(StandInMac.id)&name=Studio&url=https%3A%2F%2F192.168.1.20%3A8443&cert=\(mac.cert)&code=\(PairingTests.code)"
    }

    private func flow() -> ConnectFlow {
        mac.set { $0.code = PairingTests.code }
        return ConnectFlow(Macs(world: .standIn([mac], pace: .quick)))
    }

    @Test func toTheMacsYes() async throws {
        let flow = flow()
        #expect(flow.step == .start)
        flow.scan()
        #expect(flow.step == .scan)
        #expect(flow.found(link) && flow.step == .finding("Studio"))
        // The camera still sees it.
        #expect(!flow.found(link))
        try await eventually { mac.isAskedToPair }
        try await eventually { if case .confirm = flow.step { true } else { false } }
        guard case let .confirm(name, check) = flow.step else { return }
        #expect(name == "Studio" && check.count == 6 && check.allSatisfy(\.isNumber))
        mac.decide()
        try await eventually { flow.step == .done("Studio", needs: 10) }
        #expect(flow.macs.all.map(\.name) == ["Studio"] && !flow.isAnother)
        #expect(ConnectFlow(flow.macs).isAnother)
    }

    @Test func aMacThatForgotThisPhone() async throws {
        let frame = Frame(Macs(world: .standIn([mac], pace: .quick)), settings: try #require(UserDefaults(suiteName: UUID().uuidString)))
        #expect(frame.connecting?.lapsed == nil)
        frame.connect(again: "Studio")
        #expect(frame.connecting?.lapsed == "Studio")
        #expect(Says(.start, isAnother: true, again: "Studio").title == "Connect Studio again")
        #expect(Says(.start, isAnother: true).title == "Connect another Mac")
        #expect(Says(.start, isAnother: false).title == "Connect your Mac")
    }

    @Test func aCodeThatIsNotOurs() {
        let flow = flow()
        flow.scan()
        for (text, words) in [
            ("https://example.com", "That isn’t the code"), (link.replacing("v1", with: "v2"), "newer Taskboard"),
            (link.replacing("192.168.1.20", with: "example.com"), "doesn’t lead to a Mac"),
        ] {
            #expect(!flow.found(text) && flow.step == .scan)
            #expect(flow.scanProblem?.contains(words) == true, "\(text)")
        }
        flow.found(link)
        #expect(flow.scanProblem == nil && flow.step == .finding("Studio"))
        flow.stop()
    }

    @Test func notAllowedThenScannedAgain() async throws {
        let flow = flow()
        flow.found(link)
        try await eventually { mac.isAskedToPair }
        mac.decide(("declined", "No."))
        try await eventually { if case .failed = flow.step { true } else { false } }
        guard case let .failed(failure) = flow.step else { return }
        #expect(failure.title == "Not allowed on Studio" && failure.ways == [.scan] && flow.macs.all.isEmpty)
        flow.scan()
        #expect(flow.step == .scan)
        flow.cancel()
        #expect(flow.step == .start)
    }

    @Test func notThereThenTriedAgain() async throws {
        let flow = flow()
        mac.set { $0.answersAt = [] }
        flow.found(link)
        try await eventually { if case .failed = flow.step { true } else { false } }
        mac.set { $0.answersAt = [StandInMac.local] }
        flow.again()
        #expect(flow.step == .finding("Studio"))
        try await eventually { mac.isAskedToPair }
        flow.stop()
    }

    /// Leaving takes the question with it: a yes that comes later connects nothing.
    @Test func leftWhileTheMacAsks() async throws {
        let flow = flow()
        flow.found(link)
        try await eventually { mac.isAskedToPair }
        flow.cancel()
        mac.decide()
        try await Task.sleep(for: .milliseconds(200))
        #expect(flow.step == .start && flow.macs.all.isEmpty)
    }

    @Test func whatMayHelp() {
        let ways: [(PairSession.Problem, [ConnectFlow.Failure.Way])] = [
            (.unreachable(.noPermission), [.settings, .scan]), (.unreachable(.notFound), [.again, .scan]), (.expired("x"), [.scan]),
            (.refused(.badCode, "x"), [.scan]), (.checkDiffers, [.scan]), (.faceCancelled, [.again, .scan]), (.faceUnavailable, [.settings, .again]),
            (.keys, [.again]), (.lost, [.again, .scan]),
        ]
        for (problem, way) in ways { #expect(ConnectFlow.Failure(problem, "Studio").ways == way, "\(problem)") }
        // Connecting is about the Mac's own network.
        #expect(!ways.contains { ConnectFlow.Failure($0.0, "Studio").text.contains("Tailscale") })
    }

    /// A simulator has no camera, so the link is opened from outside.
    @Test func openedLink() async throws {
        let macs = Macs(world: .standIn([mac], pace: .quick)), frame = Frame(macs, settings: UserDefaults(suiteName: "test-\(UUID().uuidString)")!)
        mac.set { $0.code = PairingTests.code }
        macs.foreground()
        frame.open(try #require(URL(string: link)))
        try await eventually { mac.isAskedToPair }
        mac.decide()
        try await eventually { if case .done = frame.connecting?.step { true } else { false } }
        frame.endConnecting()
        #expect(frame.connecting == nil)
        try await eventually { frame.needs == 10 }
    }
}
