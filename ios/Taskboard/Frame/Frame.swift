import Foundation
import Observation
import SwiftUI

enum TabPlace: String, CaseIterable, Identifiable {
    case needs, goals, ideas, releases

    var id: Self { self }

    var title: String {
        switch self {
        case .needs: "Needs me"
        case .goals: "Goals"
        case .ideas: "Ideas"
        case .releases: "Releases"
        }
    }

    var icon: Icon {
        switch self {
        case .needs: .needs
        case .goals: .goals
        case .ideas: .ideas
        case .releases: .releases
        }
    }
}

/// What New makes.
enum NewThing: String, CaseIterable, Identifiable {
    case task, goal, idea, issue

    var id: Self { self }

    var title: String {
        switch self {
        case .task: "Task"
        case .goal: "Goal"
        case .idea: "Idea"
        case .issue: "Backlog item"
        }
    }

    var icon: Icon {
        switch self {
        case .task: .task
        case .goal: .goals
        case .idea: .ideas
        case .issue: .backlog
        }
    }
}

/// Where the owner is in the app, and what's open over it.
@MainActor @Observable
final class Frame {
    enum Sheet: Identifiable, Hashable {
        case macs, reach
        var id: Self { self }
    }

    let macs: Macs
    let desk: NeedsDesk
    private(set) var tab = TabPlace.needs
    /// What's open in each tab, on top of its list.
    var paths: [TabPlace: NavigationPath] = [:]
    /// Counts the taps on the tab that's already open, which bring its list back to the top.
    private(set) var tops: [TabPlace: Int] = [:]
    var sheet: Sheet?
    var isMenuOpen = false
    /// A Mac is being connected, over everything else. Always there while there's no Mac.
    private(set) var connecting: ConnectFlow?
    private(set) var undos: [Undo] = []
    private(set) var offersTailscale: Bool

    private var chosen: String?
    /// What's being written, over everything else.
    var composing: Composer?
    let drafts: Drafts
    @ObservationIgnored var makeListener: () -> any Listener = { SpeechListener() }
    @ObservationIgnored let settings: UserDefaults
    @ObservationIgnored let cutForms = CutForms()

    private static let tailscaleKey = "tailscale-offered"
    private static let droppedKey = "dropped-issues"

    init(_ macs: Macs, settings: UserDefaults = .standard, drafts: Files = .drafts) {
        self.macs = macs
        self.drafts = Drafts(drafts)
        self.settings = settings
        desk = NeedsDesk(settings: settings)
        offersTailscale = !settings.bool(forKey: Self.tailscaleKey)
        dropped = (settings.data(forKey: Self.droppedKey).flatMap { try? JSONDecoder().decode([DroppedIssue].self, from: $0) } ?? [])
            .filter { Calendar.current.isDateInToday($0.at) }
        // What was put off before it is settled by now.
        desk.didAct = { [weak self] in self?.undos = [] }
        if macs.all.isEmpty, !macs.isLocked { connect() }
    }

    /// Reads the Macs, if the app was started while the phone was locked.
    func unlock() {
        guard macs.isLocked else { return }
        macs.unlock()
        if macs.all.isEmpty, !macs.isLocked { connect() }
    }

    // MARK: - Macs

    /// The one Mac every tab is about. Nil for all of them.
    var only: MacStore? { macs.all.count > 1 ? chosen.flatMap { macs[$0] } : nil }
    /// The Macs whose work is on the screen.
    var shown: [MacStore] { only.map { [$0] } ?? macs.all }
    var needs: Int { shown.reduce(0) { $0 + ($1.mac?.needs ?? 0) } }
    var lost: [Lost] { Lost.about(shown.map(\.reading), offersTailscale: offersTailscale) }

    func show(only mac: MacStore?) { chosen = mac?.id }

    func tryAgain(_ ids: [String]) { ids.forEach { macs[$0]?.tryNow() } }

    /// It's offered once, whichever way the owner answers.
    func tailscaleWasOffered() {
        offersTailscale = false
        settings.set(true, forKey: Self.tailscaleKey)
    }

    // MARK: - Connecting

    /// `again` is the Mac that no longer knows this iPhone, when it's for that one.
    func connect(again name: String? = nil) {
        sheet = nil
        isMenuOpen = false
        connecting = ConnectFlow(macs, again: name)
    }

    /// Done, or not after all. Without a Mac there's nothing else to show.
    func endConnecting() {
        connecting?.stop()
        connecting = nil
        if macs.all.isEmpty { connect() }
    }

    #if DEBUG
    /// A pairing link opened from outside, since a simulator has no camera.
    func open(_ url: URL) {
        connect()
        connecting?.found(url.absoluteString)
    }
    #endif

    // MARK: - Tabs

    func go(to tab: TabPlace) {
        if tab == self.tab {
            paths[tab] = nil
            tops[tab, default: 0] += 1
        } else {
            self.tab = tab
            // What can be undone is about the list that was just left.
            undos = []
        }
    }

    /// Opens what a notification is about, over whatever was open.
    func open(_ place: Place) {
        unlock()
        guard macs[place.mac] != nil else { return }
        if connecting != nil { endConnecting() }
        composing?.keepDraft()
        sheet = nil
        isMenuOpen = false
        if chosen != nil { chosen = place.mac }
        if tab != place.tab { go(to: place.tab) }
        paths[place.tab] = NavigationPath([place])
    }

    /// Opens a page on top of what's open in this tab.
    func push(_ page: some Hashable) { paths[tab, default: NavigationPath()].append(page) }

    /// Opens a page where the last one was.
    func replace(with page: some Hashable) {
        pop()
        push(page)
    }

    func pop() { if !isAtRoot { paths[tab]?.removeLast() } }

    /// Opens something in a tab, on top of what's open there.
    func open(_ place: some Hashable, in tab: TabPlace) {
        if tab != self.tab { go(to: tab) }
        push(place)
    }

    var isAtRoot: Bool { paths[tab]?.isEmpty ?? true }
    /// The backlog is a list like a tab's own, so the tabs stay under it.
    var isOnBacklog = false
    var showsTabs: Bool { isAtRoot || isOnBacklog }

    /// The backlog's items that were dropped from this iPhone, last first. The Macs list only what's open.
    var dropped: [DroppedIssue] = [] {
        didSet { settings.set(try? JSONEncoder().encode(dropped), forKey: Self.droppedKey) }
    }

    // MARK: - Something new

    /// Opens the form, with the draft that was left in it.
    func write(_ thing: NewThing) { composing = Composer(thing, in: self) }
    /// Opens the form with words that are written already. `over` is the plan they're from, when its page stays open under it.
    func write(_ words: Composer.Bringing, over plan: PlanPlace? = nil) {
        let composer = Composer(words, in: self)
        composer.over = plan
        composing = composer
    }

    // MARK: - Undo

    func offer(_ undo: Undo) { undos.append(undo) }
    func drop(_ undo: Undo) { undos.removeAll { $0.id == undo.id } }
}
