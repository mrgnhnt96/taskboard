import SwiftUI

/// Something of a Mac's work with a page of its own.
struct WorkPlace: Hashable {
    enum Page: Hashable { case goal(String), task(String), issue(String) }

    /// The Mac's id. Two Macs have the same refs.
    let mac: String
    let page: Page

    init(_ mac: MacStore, _ page: Page) {
        self.mac = mac.id
        self.page = page
    }
}

/// A list on top of a tab's own.
enum LongList: Hashable { case backlog, search(SearchGroup) }

extension Frame {
    func open(_ place: WorkPlace) { paths[tab, default: NavigationPath()].append(place) }
    func open(_ list: LongList) { paths[tab, default: NavigationPath()].append(list) }

    /// From where a question or a design is only named to where it's answered.
    func answer(_ key: String?, on mac: MacStore) {
        go(to: .needs)
        if let key { paths[.needs] = NavigationPath([NeedsPlace.item(mac: mac.id, key: key)]) }
    }
}

struct WorkScreen: View {
    let mac: String
    let page: WorkPlace.Page
    @Environment(Frame.self) private var frame
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        if let mac = frame.macs[mac] {
            Group {
                switch page {
                case let .goal(ref): GoalPage(mac: mac, ref: ref)
                case let .task(ref): TaskPage(mac: mac, ref: ref)
                case let .issue(ref): IssuePage(mac: mac, ref: ref)
                }
            }
            .toolbarVisibility(.hidden, for: .navigationBar)
        } else {
            // Its Mac was removed while this was open.
            Color.clear.onAppear { dismiss() }
        }
    }
}

/// A row that opens a page of its own.
struct WorkLink<Label: View>: View {
    let place: WorkPlace
    @ViewBuilder let label: Label
    @Environment(Frame.self) private var frame

    init(_ mac: MacStore, _ page: WorkPlace.Page, @ViewBuilder label: () -> Label) {
        place = WorkPlace(mac, page)
        self.label = label()
    }

    var body: some View { Button { frame.open(place) } label: { label }.buttonStyle(.wholeRow) }
}

struct BackButton: View {
    @Environment(\.dismiss) private var dismiss

    var body: some View { IconButton(icon: .back, label: "Back") { dismiss() } }
}

/// An icon that's a button on its own.
struct IconButton: View {
    let icon: Icon
    let label: String
    let press: () -> Void

    var body: some View {
        Button(action: press) {
            Glyph(icon).foregroundStyle(Palette.text).frame(width: Size.hit, height: Size.hit)
                .background(Palette.raised.opacity(0.72), in: .circle)
                .contentShape(.circle)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
    }
}
