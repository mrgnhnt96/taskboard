import SwiftUI

/// Chooses which Macs the tabs are about, and connects more.
struct MacsSheet: View {
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        let all = frame.macs.all, isMany = all.count > 1
        SheetFrame(isMany ? "Show work from" : "Mac") {
            if isMany {
                Choice(icon: .needs, title: "All Macs", isChosen: frame.only == nil) { choose(nil) }
            }
            ForEach(all) { mac in
                if isMany {
                    Choice(icon: mac.isGone ? .off : .mac, title: mac.name, about: mac.doing, isChosen: frame.only === mac) { choose(mac) }
                } else {
                    NeededRow(icon: mac.isGone ? .off : .mac, title: mac.name, how: mac.doing).padding(.horizontal, Space.gutter)
                }
            }
            Palette.divider.frame(height: 1).padding(.vertical, Space.related)
            Choice(icon: .gauge, title: "Hours, usage and alerts", leads: true) {
                dismiss()
                frame.push(isMany ? MacRoute.all : .one(all.first?.id ?? ""))
            }
            Choice(icon: .plus, title: isMany ? "Connect a Mac" : "Connect another Mac") { frame.connect() }
        }
    }

    private func choose(_ mac: MacStore?) {
        Haptic.choose.play()
        frame.show(only: mac)
        dismiss()
    }
}

private extension MacStore {
    /// In the sheet, where there's room for one thing.
    var doing: String {
        if isGone { return reading.isAway ? "On another network" : "Can’t reach it" }
        guard isConnected, let mac else { return "Looking for it" }
        return switch mac.running.tasks {
        case 0: "No agents working"
        case 1: "1 agent working"
        case let count: "\(count) agents working"
        }
    }
}

/// How to reach a Mac from anywhere. It's never needed on the Mac's own network.
struct ReachSheet: View {
    /// The one Mac it's about. Nil for all of them.
    var mac: MacStore?
    @Environment(Frame.self) private var frame
    @Environment(\.openURL) private var openURL

    static let store = URL(string: "https://apps.apple.com/app/tailscale/id1470499037")!

    var body: some View {
        SheetFrame("From other networks") {
            VStack(alignment: .leading, spacing: Space.gutter) {
                Text("Tailscale is a private network app. With it on this iPhone and on a Mac, the two can connect from anywhere.")
                    .type(.body).foregroundStyle(Palette.prose)
                VStack(alignment: .leading, spacing: 0) {
                    NeededRow(icon: .phone, title: "On this iPhone", how: "Install Tailscale and sign in.")
                    NeededRow(
                        icon: .mac, title: whereElse,
                        how: "Install it and sign in to the same account. You won’t need to scan the code again."
                    )
                }
                Button("Get Tailscale") { openURL(Self.store) }.buttonStyle(.main)
            }
            .padding(.horizontal, Space.gutter)
            .padding(.vertical, Space.related)
        }
        .onAppear { frame.tailscaleWasOffered() }
    }

    private var whereElse: String {
        guard let mac else { return "On each Mac, next time you’re there" }
        return mac.isGone || mac.isAwayNow ? "On \(mac.name), next time you’re there" : "On \(mac.name)"
    }
}

/// Where a new task, goal, idea or backlog item will be written.
struct NewSheet: View {
    let thing: NewThing

    var body: some View {
        SheetFrame("New \(thing.title.lowercased())") { QuietBlock(title: "This form isn’t here yet") }
    }
}
