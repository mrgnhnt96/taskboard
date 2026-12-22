import Foundation
import Observation

/// What's searched for. The kind that was looked at comes first.
enum SearchGroup: String, CaseIterable, Hashable {
    case goal, task, issue

    var title: String {
        switch self {
        case .goal: "Goals"
        case .task: "Tasks"
        case .issue: "Backlog"
        }
    }

    static func order(from first: Self) -> [Self] { first == .issue ? [.issue, .goal, .task] : allCases }
}

/// Looks for words on every shown Mac at once.
@MainActor @Observable
final class Searching {
    struct Found: Identifiable {
        let mac: MacStore
        let hit: Hits.Hit
        var id: String { "\(mac.id) \(hit.kind) \(hit.id)" }

        /// What's still open is more likely what's meant.
        var isOpen: Bool { !["done", "archived", "drop", "defer", "fixed"].contains(hit.state ?? "") }
    }

    /// What's in the field. A view that watches it misses a change when two come in one frame.
    var text = "" { didSet { if text != oldValue { ask() } } }
    /// The words the results are of. Nil before any were found out about.
    private(set) var words: String?
    private(set) var found: [SearchGroup: [Found]] = [:]
    private(set) var isLooking = false
    /// Macs that couldn't be asked.
    private(set) var silent: [String] = []
    private(set) var recent: [String]
    @ObservationIgnored private let settings: UserDefaults
    @ObservationIgnored private let pause: Duration
    @ObservationIgnored private var macs: [MacStore] = []
    @ObservationIgnored private var asking: Task<Void, Never>?
    private static let key = "recent-searches"

    init(settings: UserDefaults, pause: Duration = .milliseconds(250)) {
        self.settings = settings
        self.pause = pause
        recent = settings.stringArray(forKey: Self.key) ?? []
    }

    var isEmpty: Bool { found.values.allSatisfy(\.isEmpty) }

    /// Looks again on these, for when they changed or the page is back.
    func follow(_ macs: [MacStore]) {
        self.macs = macs
        ask()
    }

    private func ask() {
        asking?.cancel()
        asking = Task { await look(for: text, on: macs) }
    }

    /// Cancelled when the words change before it's done, so only the last ones are shown.
    func look(for text: String, on macs: [MacStore]) async {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else {
            (words, found, silent, isLooking) = (nil, [:], [], false)
            return
        }
        isLooking = true
        do { try await Task.sleep(for: pause) } catch { return }
        var all: [SearchGroup: [Found]] = [:], silent: [String] = [], hasSearched = false
        await withTaskGroup(of: Answer.self) { group in
            for mac in macs {
                for kind in SearchGroup.allCases { group.addTask { await Self.ask(mac, kind, text) } }
            }
            for await (mac, kind, answer) in group {
                switch answer {
                case let .success(hits):
                    hasSearched = true
                    all[kind, default: []] += hits.hits.map { Found(mac: mac, hit: $0) }
                // Too few letters to look for.
                case let .failure(.refused(refusal)) where refusal.status == 400: break
                case .failure: if !silent.contains(mac.name) { silent.append(mac.name) }
                }
            }
        }
        guard !Task.isCancelled else { return }
        isLooking = false
        found = all.mapValues { $0.sorted { ($0.isOpen ? 1 : 0, $0.hit.score, $1.id) > ($1.isOpen ? 1 : 0, $1.hit.score, $0.id) } }
        self.silent = silent.sorted()
        words = hasSearched || !silent.isEmpty ? text : nil
    }

    private typealias Answer = (MacStore, SearchGroup, Result<Hits, MacError>)

    private static func ask(_ mac: MacStore, _ kind: SearchGroup, _ text: String) async -> Answer {
        do throws(MacError) { return (mac, kind, .success(try await mac.read(.search(text, kind: kind.rawValue)))) } catch {
            return (mac, kind, .failure(error))
        }
    }

    /// Kept once a result was opened: then the words were the right ones.
    func keep(_ text: String) {
        let text = text.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !text.isEmpty else { return }
        recent = Array(([text] + recent.filter { $0.caseInsensitiveCompare(text) != .orderedSame }).prefix(6))
        settings.set(recent, forKey: Self.key)
    }
}
