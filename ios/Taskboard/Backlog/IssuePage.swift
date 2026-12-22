import SwiftUI

/// One item of a backlog: what happens, and starting or dropping it.
struct IssuePage: View {
    let mac: MacStore
    let ref: String
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss
    @State private var page: Page<Issue>
    @State private var doing = Doing()
    /// The task it became.
    @State private var made: Made?

    init(mac: MacStore, ref: String) {
        self.mac = mac
        self.ref = ref
        _page = State(initialValue: mac.issue(ref))
    }

    var body: some View {
        if let issue = page.value { whole(issue) } else {
            WorkMissing(mac: mac, what: "item", trouble: page.trouble, refresh: page.refresh)
        }
    }

    private func whole(_ issue: Issue) -> some View {
        let isOpen = issue.rest.state == "open" && made == nil
        let look = Appearance(
            word: made != nil ? "Started" : isOpen ? "\(issue.kind.name) · \(Ago.words(issue.createdAt, .now))" : "Dropped", icon: issue.kind.icon, tone: .plain
        )
        return WorkFrame(
            mac: mac, title: issue.title, tone: .plain, buttons: buttons(issue, isOpen), doing: doing, refresh: page.refresh
        ) {
            WorkField(
                look: look, title: issue.title, sentence: made.map { "Now task \($0.ref)" },
                meta: [issue.ref, issue.project, frame.name(of: mac)].compactMap(\.self).joined(separator: " · ")
            ) {
                if let goal = issue.goal { GoalLinkButton(goal: goal, mac: mac).accessibilityIdentifier("item.goal-link") }
            }
        } content: {
            part("What happens", "item.detail", "detail", issue.rest.detail, issue)
            part("What it said", "item.said", "said", issue.rest.said, issue, isMono: true)
            part("Suggested fix", "item.how", "how", issue.rest.how, issue)
        }
        .onChange(of: issue.rest.state) { doing.moved() }
    }

    @ViewBuilder private func part(_ title: String, _ id: String, _ field: String, _ text: String?, _ issue: Issue, isMono: Bool = false) -> some View {
        if let text, !text.isEmpty {
            WorkPart(title, id: id) {
                let long = FoldedText(mac: mac, ref: ref, field: field, text: text, isCut: issue.rest.cut.contains(field), isMono: isMono)
                if isMono { long.modifier(Sunken()) } else { long.padding(.horizontal, Space.gutter) }
            }
        }
    }

    func buttons(_ issue: Issue, _ isOpen: Bool) -> [WorkButton] {
        if let made { return [WorkButton(title: "Open the task", isMain: true, opens: true) { frame.open(WorkPlace(mac, .task(made.ref))) }] }
        guard isOpen else {
            guard mac.canReopenIssues, issue.rest.state == "drop" else { return [] }
            return [WorkButton(title: "Reopen", isMain: true) {
                doing.perform(.reopen, on: mac) { .reopenIssue(ref) } then: { _ in frame.dropped.removeAll { $0.mac == mac.id && $0.issue.ref == ref } }
            }]
        }
        return [
            WorkButton(title: "Drop") {
                doing.perform(.drop, on: mac) { .dropIssue(ref) } then: { _ in
                    frame.dropped(issue.row, on: mac, doing)
                    dismiss()
                }
            },
            WorkButton(title: "Start", isMain: true, face: true) {
                doing.perform(.promote, on: mac) { .promote(ref) } then: { made = $0 }
            },
        ]
    }
}
