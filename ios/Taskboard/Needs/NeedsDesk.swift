import Foundation
import Observation

/// An answer that waits on the Mac until its work hours start. Its question isn't among those that wait on the owner. This
/// phone remembers what it sent, for a Mac that doesn't list them and until the others did.
struct HeldAnswer: Codable, Equatable, Identifiable {
    let mac: String
    let item: NeedsItem
    let said: String
    /// `at 8:00 AM`, on the Mac's clock.
    let time: String
    let ends: Date

    /// `until` is a minute on the Mac's clock: `2026-12-21T08:00`.
    @MainActor init?(mac: MacStore, item: NeedsItem, said: String, until: String) {
        var calendar = Calendar.current
        if let zone = mac.mac.flatMap({ TimeZone(identifier: $0.tz) }) { calendar.timeZone = zone }
        guard let ends = Hours.date(until, calendar: calendar), let time = Hours.next(until, calendar: calendar) else { return nil }
        self.mac = mac.id
        self.item = item
        self.said = said
        self.time = time
        self.ends = ends
    }

    /// As its Mac lists it.
    @MainActor init?(mac: MacStore, item: NeedsItem) {
        guard let held = item.held else { return nil }
        self.init(mac: mac, item: item, said: held.said, until: held.until)
    }

    var id: String { "\(mac) \(item.id)" }
}

extension MacStore {
    /// Whether it lists the answers it holds, and lets go of them.
    var listsHeld: Bool { mac?.features.contains("held") == true }
}

/// Everything that waits on the owner, from every shown Mac: the list, what was put off, and what goes out later.
@MainActor @Observable
final class NeedsDesk {
    let items = Together<NeedsItem>({ $0.needs() }, comesFirst: NeedsDesk.comesFirst)
    /// Each Mac's soonest back is first.
    let later = Together<NeedsItem>({ $0.needs(later: true) }) { ($0.later?.until ?? "9") < ($1.later?.until ?? "9") }
    private let holding = Together<NeedsItem>({ $0.held() }) { _, _ in true }
    let closed = ClosedList()
    let handled = HandledList()
    /// Shown a moment longer in their old place, to say how they ended.
    private var leaving: [(matter: Matter, place: Int)] = []
    private var answers: [HeldAnswer]
    /// Called when the owner did something that can't be undone.
    @ObservationIgnored var didAct: () -> Void = {}

    @ObservationIgnored private var matters: [String: Matter] = [:]
    /// What the list showed last, to know where something was when it ends.
    @ObservationIgnored private var order: [String] = []
    @ObservationIgnored private let settings: UserDefaults
    @ObservationIgnored private let pause: Duration

    private static let heldKey = "held-answers"
    private nonisolated static func comesFirst(_ a: NeedsItem, _ b: NeedsItem) -> Bool { (a.urgent ? 0 : 1, a.at) < (b.urgent ? 0 : 1, b.at) }

    init(settings: UserDefaults = .standard, pause: Duration = .milliseconds(1100)) {
        self.settings = settings
        self.pause = pause
        answers = settings.data(forKey: Self.heldKey).flatMap { try? JSONDecoder().decode([HeldAnswer].self, from: $0) } ?? []
        // A matter may be older than its Mac's list, as the copy the app starts with.
        items.didRead = { [weak self] mac, items in items.forEach { self?.matters["\(mac.id) \($0.id)"]?.learn($0) } }
        later.didRead = { [weak self] mac, items in items.forEach { self?.matters["\(mac.id) \($0.id)"]?.learn($0) } }
        holding.didRead = { [weak self] mac, items in self?.holds(items, on: mac) }
    }

    /// The one model of an item, wherever it's shown.
    func matter(_ mac: MacStore, _ item: NeedsItem) -> Matter {
        let id = "\(mac.id) \(item.id)", old = matters[id]
        if let old, old.mac === mac { return old }
        // The Mac was connected again. What was typed is still the owner's.
        let matter = Matter(mac, item, desk: self, draft: old?.draft ?? .init(), held: answers.first { $0.id == id && $0.ends > .now })
        matters[id] = matter
        return matter
    }

    func matter(_ mac: String, _ key: String) -> Matter? { matters["\(mac) \(key)"] }

    // MARK: - The list

    /// Most urgent first.
    var rows: [Matter] {
        var rows = items.rows.map { matter($0.mac, $0.item) }.filter(\.isWaiting)
        // What was just brought back takes its place at once, before its Mac lists it again.
        for back in later.rows.map({ matter($0.mac, $0.item) }) where back.isWaiting && !rows.contains(where: { $0 === back }) {
            rows.insert(back, at: rows.firstIndex { Self.comesFirst(back.item, $0.item) } ?? rows.count)
        }
        for one in leaving.sorted(by: { $0.place < $1.place }) where !rows.contains(where: { $0 === one.matter }) {
            rows.insert(one.matter, at: min(one.place, rows.count))
        }
        order = rows.map(\.id)
        return rows
    }

    /// What's still to be dealt with, after this one.
    func next(after matter: Matter) -> Matter? { rows.first { $0 !== matter && $0.outcome == nil } }

    var putOff: [Matter] { later.rows.map { matter($0.mac, $0.item) }.filter { $0.isPutOff && $0.outcome == nil } }

    /// Closes one again that was opened from the closed ones.
    func closeAgain(_ item: ClosedTodo, on mac: MacStore) async {
        func open() -> NeedsItem? { items.rows.first { $0.mac === mac && $0.item.kind == .todo && $0.item.ref == item.ref }?.item }
        // The Mac may not have listed it yet.
        if open() == nil { await items.refresh() }
        guard let open = open() else { return }
        await matter(mac, open).close(item.how)
    }

    func ended(_ matter: Matter) {
        if matter.outcome?.isElsewhere == false { didAct() }
        guard let place = order.firstIndex(of: matter.id) else { return }
        leaving.append((matter, place))
        Task {
            try? await Task.sleep(for: pause)
            leaving.removeAll { $0.matter === matter }
        }
    }

    /// It ended, and events since were missed: if it's listed again, it starts over.
    func forget(_ matter: Matter) {
        guard matters[matter.id] === matter else { return }
        matters[matter.id] = nil
    }

    func follow(_ macs: [MacStore]) {
        items.follow(macs)
        later.follow(macs)
        holding.follow(macs.filter(\.listsHeld))
        closed.follow(macs)
        handled.follow(macs)
    }

    func refresh() async {
        await items.refresh()
        await later.refresh()
        await holding.refresh()
        await closed.refresh()
        await handled.refresh()
    }

    /// Looks one up on its Mac, among the put off and the answered ones too. Nil when it doesn't wait any more.
    func find(_ key: String, on mac: MacStore) async throws(MacError) -> NeedsItem? {
        for list in [.needs(), .needs(later: true)] + (mac.listsHeld ? [.held] : []) as [ListRead<NeedsItem>] {
            var cursor: String?
            repeat {
                let page = try await mac.read(list.page(cursor))
                if let item = page.items.first(where: { $0.key == key }) { return item }
                cursor = page.next
            } while cursor != nil
        }
        return nil
    }

    // MARK: - Going out later

    /// The soonest first.
    func held(on macs: [MacStore]) -> [HeldAnswer] {
        let ids = Set(macs.map(\.id))
        return answers.filter { ids.contains($0.mac) && $0.ends > .now }.sorted { $0.ends < $1.ends }
    }

    /// A Mac listed the answers it holds, and what this phone remembers is no more than those.
    private func holds(_ items: [NeedsItem], on mac: MacStore) {
        let listed = items.compactMap { item in HeldAnswer(mac: mac, item: item) }
        answers = answers.filter { $0.mac != mac.id } + listed
        saveHeld()
        for answer in listed { matters[answer.id]?.learn(answer.item, answer) }
        let ids = Set(listed.map(\.id))
        for (id, matter) in matters where matter.mac === mac && !ids.contains(id) { Task { await matter.isNotHeld() } }
    }

    /// The question of a held answer, which its Mac lists nowhere else.
    func heldItem(_ key: String, on mac: MacStore) -> NeedsItem? { held(on: [mac]).first { $0.item.key == key }?.item }

    func hold(_ answer: HeldAnswer) {
        answers.removeAll { $0.id == answer.id }
        answers.append(answer)
        saveHeld()
    }

    func release(_ id: String) {
        guard answers.contains(where: { $0.id == id }) else { return }
        answers.removeAll { $0.id == id }
        saveHeld()
    }

    /// Waits for each to go out, and stops showing it then.
    func watchHeld() async {
        while let next = answers.map(\.ends).min(), !Task.isCancelled {
            if next > .now { try? await Task.sleep(for: .seconds(next.timeIntervalSinceNow)) }
            guard !Task.isCancelled else { return }
            answers.removeAll { $0.ends <= .now }
            saveHeld()
        }
    }

    private func saveHeld() { settings.set(try? JSONEncoder().encode(answers), forKey: Self.heldKey) }
}
