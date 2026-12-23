import Foundation
import Testing
import UserNotifications
@testable import Runner

/// What a push says, and the buttons the extension gives it.
struct PushedTests {
    /// A push from the contract, as the extension gets it.
    private static func content(_ name: String, options: [String]? = nil) throws -> UNMutableNotificationContent {
        let push = try #require(Contract.objects("pushes").first { $0["name"] as? String == name })
        var payload = push["payload"] as! [String: Any]
        let aps = payload["aps"] as! [String: Any], words = aps["alert"] as! [String: String]
        let content = UNMutableNotificationContent()
        (content.title, content.body, content.categoryIdentifier) = (words["title"]!, words["body"]!, aps["category"] as! String)
        if let options {
            var tb = payload["tb"] as! [String: Any], ask = tb["ask"] as! [String: Any]
            ask["options"] = options
            tb["ask"] = ask
            payload["tb"] = tb
            content.body = "Which?\nwebapp" + options.enumerated().map { "\n\($0 + 1). \($1)" }.joined()
        }
        content.userInfo = payload
        return content
    }

    @Test func readsEveryPush() throws {
        let known = Dictionary(uniqueKeysWithValues: AlertButtons.fixed.map { ($0.identifier, $0.actions) })
        var alerts = 0
        for push in Contract.objects("pushes") {
            let payload = push["payload"] as! [String: Any], name = push["name"] as! String
            guard !name.hasPrefix("withdraw") else {
                #expect(TakenBack(payload) != nil && Pushed(payload) == nil, "\(name)")
                continue
            }
            alerts += 1
            let pushed = try #require(Pushed(payload), "\(name)"), category = (payload["aps"] as! [String: Any])["category"] as! String
            #expect(TakenBack(payload) == nil && pushed.what != .unknown, "\(name)")
            // An alert the app posts itself carries the same.
            #expect(Pushed(pushed.userInfo) == pushed, "\(name)")
            let actions = try #require(known[category], "\(name)"), opens = category.hasSuffix(".open")
            #expect(actions.filter { $0.identifier != AlertButtons.reply }.count == (opens ? 0 : pushed.ask?.options.count ?? 0), "\(name)")
            #expect(actions.contains { $0.identifier == AlertButtons.reply } == (pushed.ask?.picker == false && !opens), "\(name)")
        }
        #expect(alerts > 0)
    }

    @Test func nothingIsSentFromALockedPhone() {
        let actions = AlertButtons.fixed.flatMap(\.actions)
        // Opening the app unlocks it too.
        #expect(!actions.isEmpty && actions.allSatisfy { $0.options.contains(.authenticationRequired) || $0.identifier == AlertButtons.question })
    }

    @Test func theButtonsSayTheAnswers() throws {
        let asked = try #require(WordedAlert(Self.content("question: two options")))
        #expect(asked.category.actions.map(\.title) == ["Cart", "Account", "Reply…"])
        #expect(asked.category.actions.map(\.identifier) == ["tb.option.0", "tb.option.1", "tb.reply"])
        #expect(asked.category.actions.allSatisfy { $0.options.contains(.authenticationRequired) })
        #expect(asked.content.body == "Which page should it link from?\nwebapp" && asked.content.title == "Question")
        #expect(asked.content.categoryIdentifier == asked.category.identifier && Pushed(asked.content.userInfo) != nil)

        let pick = try #require(WordedAlert(Self.content("pick: three options")))
        #expect(pick.category.actions.map(\.title) == ["Green", "Gold", "Black"])
        #expect(pick.category.identifier != asked.category.identifier, "Each question has its own words")
    }

    @Test func aLongAnswerIsAlsoInTheText() throws {
        let long = "Keep both pages and send people to the newer one"
        let content = try Self.content("question: two options", options: ["Cart", long])
        let worded = try #require(WordedAlert(content))
        #expect(worded.category.actions.map(\.title) == ["Cart", long, "Reply…"] && worded.content.body == content.body)
    }

    @Test(arguments: ["question: no options", "question: opens in the app", "approve: design", "finished: goal"])
    func whatHasNoAnswersToPickStaysAsItIs(name: String) throws {
        #expect(try WordedAlert(Self.content(name)) == nil)
    }

    @Test func aKindItDoesNotKnow() {
        let tb: [String: Any] = ["v": 1, "mac": "mac_a", "kind": "weather", "what": "rain", "key": "k_1"]
        #expect(Pushed(["tb": tb]) == nil && Pushed([:]) == nil && Pushed(["tb": "words"]) == nil)
    }
}
