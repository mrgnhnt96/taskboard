import SwiftUI

/// One thing on one Mac, as something outside the app names it. It has the words that came with it, for when the Mac
/// can't be reached.
struct Place: Hashable, Sendable {
    enum Spot: Hashable, Sendable {
        /// A needs item's key.
        case needs(String)
        case goal(String), goalPlan(Int), release(String)
        case readyGoals
    }

    var mac: String
    var spot: Spot
    var title: String
    var about: String
    var text: String

    var tab: TabPlace {
        switch spot {
        case .needs: .needs
        case .goal, .goalPlan, .readyGoals: .goals
        case .release: .releases
        }
    }
}

extension Pushed {
    /// What a tap opens.
    var spot: Place.Spot {
        switch (what, ref, plan) {
        case (.idle, _, _): .readyGoals
        case let (.goal, ref?, _), let (.plan, ref?, _): .goal(ref)
        case let (.plan, nil, plan?): .goalPlan(plan)
        case let (.release, ref?, _): .release(ref)
        default: .needs(key)
        }
    }
}

extension Alert {
    var place: Place { Place(mac: pushed.mac, spot: pushed.spot, title: title, about: subtitle, text: body) }
}

/// What a tapped notification opens when that isn't one thing with a page: its own words, and the goals that are ready.
struct PlaceScreen: View {
    let place: Place
    @Environment(Frame.self) private var frame
    @State private var ready = Together<GoalRow>({ $0.goals(.ready) }) { $0.updatedAt > $1.updatedAt }

    var body: some View {
        if case let .release(ref) = place.spot { ReleasePage(route: ReleaseRoute(mac: place.mac, ref: ref)) } else { words }
    }

    @ViewBuilder private var words: some View {
        let mac = frame.macs[place.mac]
        ScrollView {
            VStack(alignment: .leading, spacing: 0) {
                VStack(alignment: .leading, spacing: Space.related) {
                    if let mac, frame.macs.all.count > 1 { Text(mac.name).type(.meta).foregroundStyle(Palette.faint) }
                    Text(place.title).type(.headline).foregroundStyle(Palette.text).accessibilityAddTraits(.isHeader)
                    if !place.about.isEmpty { Text(place.about).type(.strong).foregroundStyle(Palette.text) }
                    Text(place.text).type(.body).foregroundStyle(Palette.prose)
                    if let mac, let lost = Lost.item(on: mac.reading) { Notice(lost, tone: .idle).padding(.top, Space.item) }
                }
                .padding(.horizontal, Space.gutter)
                .padding(.vertical, Space.group)
                if place.spot == .readyGoals {
                    ForEach(ready.rows) { one in
                        WorkLink(one.mac, .goal(one.item.ref)) {
                            GoalLine(goal: one.item, standing: GoalStanding(one.item, needs: nil), clock: one.mac.clock, showsProject: true, mac: nil)
                        }
                    }
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .background(Palette.surface)
        .onAppear { if place.spot == .readyGoals { ready.follow(mac.map { [$0] } ?? []) } }
    }
}
