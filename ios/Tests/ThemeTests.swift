import SwiftUI
import Testing
@testable import Taskboard

@MainActor
struct ThemeTests {
    @Test func everyIconIsDrawn() throws {
        for icon in Icon.allCases {
            let path = try #require(Path(svg: icon.rawValue), "\(icon)")
            #expect(!path.isEmpty && CGRect(x: 0, y: 0, width: 24, height: 24).contains(path.boundingRect), "\(icon)")
        }
        #expect(Path(svg: "M1") == nil && Path(svg: "4 4") == nil)
    }

    @Test func theFontsAreInTheApp() {
        for type in TypeStyle.allCases { #expect(UIFont(name: type.face, size: 17)?.fontName == type.face, "\(type)") }
    }

    @Test func aGoalAsItsTasks() throws {
        var goal = try #require(try goals.first)
        (goal.total, goal.done, goal.active, goal.needs, goal.failed) = (6, 2, 1, 1, 0)
        #expect(GoalThread.segments(of: goal) == [.done, .done, .running, .current, .waiting, .waiting])
        // A task that runs and asks something is counted twice.
        (goal.done, goal.active, goal.needs) = (4, 2, 2)
        #expect(GoalThread.segments(of: goal) == [.done, .done, .done, .done, .running, .running])
        goal.total = 0
        #expect(GoalThread.segments(of: goal).isEmpty)
    }

    /// The first thing that's wrong decides, and paused comes before running.
    @Test func howAGoalLooks() throws {
        var goal = try #require(try goals.first)
        (goal.state, goal.paused, goal.needs, goal.failed) = (.running, true, 1, 1)
        #expect(goal.look.word == "Failed")
        goal.failed = 0
        #expect(goal.look.word == "Needs you")
        goal.needs = 0
        #expect(goal.look.word == "Paused")
        goal.paused = false
        #expect(goal.look.word == "Running")
    }

    @Test func whenWorkHoursOpen() throws {
        var calendar = Calendar(identifier: .gregorian)
        calendar.timeZone = try #require(TimeZone(identifier: "America/Denver"))
        let friday = try Date("2026-12-18T21:00:00-07:00", strategy: .iso8601)
        #expect(Hours.next("2026-12-19T08:00", now: friday, calendar: calendar) == "at 8:00 AM")
        #expect(Hours.next("2026-12-21T13:30", now: friday, calendar: calendar) == "Monday at 1:30 PM")
        #expect(Hours.next("soon", now: friday, calendar: calendar) == nil)
    }

    private var goals: [GoalRow] {
        get throws {
            let body = try #require(Fixtures.reads.first { $0.target.contains("/goals?") }).answer
            return try JSONDecoder.phone.decode(Paged<GoalRow>.self, from: body).items
        }
    }
}
