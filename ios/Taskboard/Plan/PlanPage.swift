import SwiftUI

struct PlanPlace: Hashable {
    enum What: Hashable { case plan(Int), goal(String) }
    var mac: String
    var what: What
}

struct PlanPage: View { let place: PlanPlace; var body: some View { Text("plan") } }
