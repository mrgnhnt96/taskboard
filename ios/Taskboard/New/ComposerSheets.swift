import SwiftUI

struct KindsSheet: View {
    let composer: Composer

    var body: some View {
        SheetFrame("Make it a") {
            ForEach(NewThing.allCases) { thing in
                Choice(icon: thing.icon, title: thing.title, isChosen: thing == composer.thing) {
                    Haptic.choose.play()
                    composer.change(to: thing)
                }
            }
        }
    }
}

struct ProjectsSheet: View {
    let composer: Composer
    @Environment(Frame.self) private var frame

    var body: some View {
        let homes = composer.homes, chosen = composer.home?.id
        SheetFrame("Project") {
            LazyVStack(spacing: 0) {
                ForEach(homes) { home in
                    Choice(icon: .folder, title: home.project, about: frame.name(of: home.mac), isChosen: home.id == chosen) {
                        Haptic.choose.play()
                        composer.choose(home)
                    }
                }
                if composer.projects.hasMore {
                    SkeletonRows(count: 1).task(id: composer.projects.rows.count) { await composer.projects.more() }
                } else if homes.isEmpty {
                    if composer.projects.isLoading { SkeletonRows(count: 3) } else { QuietBlock(title: "No projects yet") }
                }
            }
        }
    }
}

struct KeepSheet: View {
    let composer: Composer

    var body: some View {
        SheetFrame("Keep this draft?") {
            Choice(icon: .tick, title: "Keep it") { composer.keepDraft() }
            Choice(icon: .bin, title: "Delete it", isGrave: true) { composer.deleteDraft() }
        }
    }
}

struct ClashSheet: View {
    let composer: Composer
    let words: Composer.Bringing
    @Environment(Frame.self) private var frame

    var body: some View {
        let kind = words.thing.title.lowercased(), draft = frame.drafts[words.thing]
        SheetFrame("You have \(words.thing == .idea ? "an" : "a") \(kind) draft") {
            Text(Draft.mix(draft.words, draft.detail)).type(.body).foregroundStyle(Palette.prose).lineLimit(8)
                .padding(.horizontal, Space.gutter)
                .padding(.bottom, Space.item)
            Choice(icon: .plus, title: "Add these words to it") { composer.settle(words, adding: true) }
            Choice(icon: .again, title: "Replace it") { composer.settle(words, adding: false) }
        }
    }
}

struct MatchSheet: View {
    let composer: Composer
    let matches: [Refusal.Match]
    @State private var chosen: String?

    var body: some View {
        let match = matches.first { $0.ref == chosen } ?? matches[0]
        SheetFrame("Already in the backlog") {
            ForEach(matches, id: \.ref) { one in
                if matches.count == 1 {
                    ItemRow(.backlog, .idle, title: one.title, about: .about(nil, .plain, one.ref))
                } else {
                    Choice(icon: .backlog, title: one.title, about: one.ref, isChosen: one.ref == match.ref) {
                        Haptic.choose.play()
                        chosen = one.ref
                    }
                }
            }
            ButtonRow {
                Button("Start a new task") { Task { await composer.send(.anew) } }.buttonStyle(.quiet)
                Button { Task { await composer.start(match) } } label: { IconLabel("Start this one", .face) }.buttonStyle(.main)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.top, Space.item)
        }
    }
}
