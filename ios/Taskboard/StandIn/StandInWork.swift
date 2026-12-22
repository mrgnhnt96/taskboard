#if DEBUG && targetEnvironment(simulator)
import Foundation

/// A read's fixture with some fields changed, for what the fixtures have only one of.
extension Fixtures {
    static func read(_ target: String, _ changes: [String: Any] = [:]) -> [String: Any] {
        let answer = reads.first { $0.target.prefix { $0 != "?" } == Target.base + target }!.answer
        return (try! JSONSerialization.jsonObject(with: answer) as! [String: Any]).merging(changes) { $1 }
    }

    static func list(_ items: [[String: Any]]) -> [String: Any] { ["items": items, "total": items.count, "next": NSNull()] }
}

extension StandInMac {
    /// Answers reads of a target with this from now on.
    func says(_ target: String, _ answer: [String: Any]) {
        let data = Fixtures.json(answer)
        set { $0.answers[Target.base + target] = data }
    }

    /// Gives it an idea in every state, a plan that waits to be run and one that failed, which waits on the owner too.
    func fill() {
        func idea(_ ref: String, _ title: String, _ state: String, _ more: [String: Any] = [:]) -> [String: Any] {
            Fixtures.read("/phone/ideas/I4", ["ref": ref, "title": title, "state": state, "questions": 0].merging(more) { $1 })
        }
        func report(_ blocks: [[String: Any]], stale: Bool = false, answers: [String: String] = [:]) -> [String: Any] {
            var round = Fixtures.read("/phone/ideas/I4")["report"] as! [String: Any]
            round["report"] = ["verdict": "fits", "why": "", "blocks": blocks]
            round["stale"] = stale
            round["answers"] = answers
            return round
        }
        let gist: [String: Any] = ["type": "gist", "text": "Orders already know their parcel, so a tracking page only needs the carrier’s status."]
        let facts: [String: Any] = ["type": "scorecard", "fit": "partly", "size": "m", "risk": "low"]
        let found: [[String: Any]] = [
            ["type": "compare", "lean": "Ask the carrier when the page opens", "options": [
                ["name": "Ask the carrier when the page opens", "pros": ["Always up to date", "Nothing to store"], "cons": ["The page waits for the carrier"]],
                ["name": "Ask every hour and keep it", "pros": ["The page opens at once"], "cons": ["Up to an hour old"]],
            ]],
            ["type": "flow", "steps": [
                ["name": "The order ships"], ["name": "An email has a link to the page", "new": true], ["name": "The page asks the carrier", "new": true],
            ]],
            ["type": "points", "title": "", "items": [
                ["short": "Two carriers have no status to ask for", "detail": "Their parcels would only show the day they left."],
                ["short": "The link has to work without signing in"],
            ]],
            ["type": "code", "items": [["what": "Where an order learns of its parcel", "file": "src/orders/ship.ts"]]],
        ]
        let who: [String: Any] = ["type": "question", "id": "who", "text": "Who can open the page?", "choices": ["Anyone with the link", "The buyer"]]
        let what: [String: Any] = ["type": "question", "id": "what", "text": "What should it say when a parcel is lost?", "choices": [String]()]
        let ideas = [
            idea("I4", "Let people split a card between friends", "reported", ["questions": 1]),
            idea("I5", "Show where a parcel is", "reported", ["questions": 1, "report": report([gist, facts, who, what] + found, answers: ["who": "Anyone with the link"])]),
            idea("I6", "Remember the last delivery address", "reported", ["report": report([gist, facts] + found, stale: true)]),
            idea("I7", "Suggest a size from past orders", "digging", ["report": NSNull()]),
            idea("I8", "Let shops write their own order emails", "reported", ["planning": true]),
            idea("I9", "Sort reviews by how much they helped", "new", ["report": NSNull()]),
            idea("I10", "Read reviews aloud", "new", ["report": NSNull(), "error": "The research took too long and was stopped."]),
            idea("I11", "A dark theme", "planned", ["goal": "G9"]),
            idea("I12", "Gift cards", "planned", ["goal": "G3"]),
            idea("I13", "A page for each brand", "shelved"),
        ]
        for idea in ideas { says("/phone/ideas/\(idea["ref"]!)", idea) }
        says("/phone/ideas", Fixtures.list(ideas))

        let ready = Fixtures.read("/phone/goals/3", [
            "ref": "G9", "name": "Dark theme", "tldr": "The shop follows the phone’s light or dark look.", "state": "ready",
            "outcome": "Every page can be read in the dark, and follows what the phone is set to.", "total": 3, "done": 0, "active": 0, "needs": 0, "now": [Any](),
            "waves": [
                ["wave": 1, "name": "Colours", "state": "waiting", "total": 1, "done": 0, "failed": 0, "stop_after": true],
                ["wave": 2, "name": "Pages", "state": "waiting", "total": 2, "done": 0, "failed": 0, "stop_after": false],
            ],
            "can": ["run", "drop"], "face_id": ["run"], "attachments": 0,
        ])
        says("/phone/goals/9", ready)
        says("/phone/goals?state=ready", Fixtures.list([ready]))
        func task(_ ref: String, _ title: String, _ wave: Int) -> [String: Any] {
            var task = (Fixtures.read("/phone/tasks")["items"] as! [[String: Any]])[1]
            task["ref"] = ref
            task["title"] = title
            task["wave"] = wave
            task["goal"] = ["ref": "G9", "name": "Dark theme"]
            task["waiting"] = NSNull()
            return task
        }
        says("/phone/tasks?goal=G9", Fixtures.list([
            task("T40", "Give every colour a dark twin", 1), task("T41", "Use them on the shop’s pages", 2), task("T42", "Use them at checkout", 2),
        ]))

        let plan = Fixtures.read("/phone/goal-plans/6")
        says("/phone/goal-plans/7", plan.merging([
            "id": 7, "words": "Email people when their order ships, with a link to track it.", "state": "failed", "goal": NSNull(), "run_dropped": NSNull(), "run": true,
            "error": "Claude couldn’t read the project’s checkout.",
        ]) { $1 })
        var needs = Fixtures.read("/phone/needs")["items"] as! [[String: Any]]
        needs.insert(needs[0].merging(["key": "k_Tw1fJk7ZmB0e", "plan": 7, "title": "Planning failed", "text": "Email people when their order ships, with a link to track it.", "urgent": false]) { $1 }, at: 1)
        says("/phone/needs", Fixtures.list(needs))
        says("/phone/goal-plans/8", plan.merging([
            "id": 8, "words": "Email people when their order ships, with a link to track it.", "state": "planning", "goal": NSNull(), "run_dropped": NSNull(),
            "step": "Reading the order code",
        ]) { $1 })
    }
}
#endif
