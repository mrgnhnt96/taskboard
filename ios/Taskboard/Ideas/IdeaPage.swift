import SwiftUI

struct IdeaPlace: Hashable { var mac: String; var ref: String }

struct IdeaPage: View { let place: IdeaPlace; var body: some View { Text("idea") } }
