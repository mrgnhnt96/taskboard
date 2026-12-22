import SwiftUI

/// Sets up a release: its name, its notes, and when it's cut.
struct CutPage: View {
    let route: CutRoute
    @Environment(Frame.self) private var frame

    var body: some View {
        if let mac = frame.macs[route.mac] { Setup(route: route, mac: mac).id(ObjectIdentifier(mac)) }
    }

    private struct Setup: View {
        let route: CutRoute
        let mac: MacStore
        @Environment(Frame.self) private var frame
        @State private var releases: Page<Releases>
        @State private var contents: ReleaseContents
        @State private var goals: Listing<GoalRow>
        @State private var form: CutForm?
        @FocusState private var focus: String?

        init(route: CutRoute, mac: MacStore) {
            self.route = route
            self.mac = mac
            _releases = State(wrappedValue: mac.releases(project: route.project))
            _contents = State(wrappedValue: ReleaseContents("unreleased", project: route.project, on: mac))
            _goals = State(wrappedValue: mac.goals(.running, project: route.project))
        }

        var body: some View {
            DetailPage("Cut a release", cancels: true) {
                PageHead(title: "Cut a release", about: .joined(route.project, frame.name(of: mac)))
            } content: {
                if let form {
                    Fields(form: form, goals: goals, focus: $focus)
                    if contents.list.total > 0 {
                        GroupHeading(title: changes(contents.list.total))
                        WorkList(contents: contents)
                    }
                } else if !mac.isGone {
                    SkeletonRows(count: 3)
                }
            } foot: {
                if let form { foot(form) }
            }
            .onChange(of: releases.value, initial: true) { _, now in if form == nil, let now { form = frame.cutForms.form(route, now) } }
            .onChange(of: goals.rows.map(\.ref)) { _, now in if goals.isLoaded, !goals.hasMore { form?.keep(Set(now)) } }
        }

        @ViewBuilder private func foot(_ form: CutForm) -> some View {
            if let lost = Lost.item(on: mac.reading) {
                Notice(lost, tone: .idle)
            } else if form.trouble == .noGoal {
                Notice(CutForm.Trouble.noGoal.words, tone: .failed, icon: .stop)
            } else if let failure = form.failure {
                Notice(failure, tone: .failed, icon: .stop) { Button("Cut again") { cut(form) } }.buttonStyle(.words)
            }
            Button { cut(form) } label: {
                HStack(spacing: Space.related) {
                    Glyph(.face)
                    Text(form.verb)
                }
            }
            .buttonStyle(.main)
            .disabled(mac.isGone || form.isSending)
        }

        private func cut(_ form: CutForm) {
            Task {
                guard let name = await form.cut(on: mac, releases.value) else {
                    if form.trouble != nil, form.trouble != .noGoal { focus = Fields.name }
                    return
                }
                frame.cutForms.drop(route)
                frame.replace(with: ReleaseRoute(mac: mac.id, project: route.project, name: name))
            }
        }
    }

    private struct Fields: View {
        static let name = "Name"
        @Bindable var form: CutForm
        let goals: Listing<GoalRow>
        @FocusState.Binding var focus: String?
        @Environment(\.accessibilityReduceMotion) private var reduceMotion

        var body: some View {
            PageSection {
                VStack(alignment: .leading, spacing: Space.gutter) {
                    WordField(label: Self.name, words: $form.name, trouble: form.trouble.flatMap { $0 == .noGoal ? nil : $0.words }, focus: $focus)
                        .textInputAutocapitalization(.never)
                        .autocorrectionDisabled()
                    WordField(label: "Notes (optional)", words: $form.notes, isTall: true, focus: $focus)
                }
            }
            if !goals.rows.isEmpty {
                PageSection("When") {
                    VStack(alignment: .leading, spacing: Space.related) {
                        AnswerRow(title: "Now", isChosen: !form.waits) { choose(waits: false) }
                        AnswerRow(title: "When goals finish", isChosen: form.waits) { choose(waits: true) }
                        if form.waits {
                            VStack(alignment: .leading, spacing: Space.related) {
                                ForEach(goals.rows) { goal in
                                    AnswerRow(
                                        title: goal.name, about: "\(goal.done) of \(goal.total) tasks", isChosen: form.goals.contains(goal.ref), isOneOfMany: true
                                    ) {
                                        Haptic.choose.play()
                                        form.choose(goal.ref)
                                    }
                                }
                                if goals.hasMore { Button("Show more") { Task { await goals.more() } }.buttonStyle(.words) }
                            }
                            .padding(.leading, Space.group + Space.item)
                            .transition(.opacity)
                        }
                    }
                }
            }
        }

        private func choose(waits: Bool) {
            Haptic.choose.play()
            withAnimation(.move.still(reduceMotion)) { form.waits = waits }
        }
    }
}
