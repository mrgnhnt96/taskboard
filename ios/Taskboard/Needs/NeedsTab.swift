import SwiftUI

/// What waits on the owner: the most urgent one ready to be answered, the rest under it.
struct NeedsTab: View {
    @Environment(Frame.self) private var frame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var sheet: NeedsSheet?
    /// The row whose Later is showing.
    @State private var swiped: String?
    /// The one the owner is dealing with. Whatever takes its place is read out next.
    @State private var acted: String?
    /// The to-do that was just reopened. It's read out once its Mac lists it.
    @State private var reopened: ClosedList.Entry?
    @AccessibilityFocusState private var focus: String?

    var body: some View {
        let desk = frame.desk, rows = desk.rows, ids = rows.map(\.id), held = desk.held(on: frame.shown)
        ScrollViewReader { scroll in
            TabPage(.needs, tone: rows.first?.tone ?? .plain, refresh: desk.refresh) {
                UnreadMacs(desk.items.unreadable, retry: desk.refresh)
                Group {
                    if let lead = rows.first {
                        LeadItem(matter: lead, focus: $focus, open: open) { acted = lead.id }
                            .id("lead \(lead.id)")
                            .transition(.opacity)
                            .onChange(of: lead.draft.picks) {
                                // Send comes into view under a pick, clear of the tab bar.
                                Task { withAnimation(.move.still(reduceMotion)) { scroll.scrollTo(LeadItem.sendID) } }
                            }
                        groups(rows.dropFirst())
                        if desk.items.hasMore { SkeletonRows(count: 2).onAppear { Task { await desk.items.more() } }.id(rows.count) }
                    } else if desk.items.isLoading {
                        LeadSkeleton()
                        SkeletonRows(count: 4)
                    } else {
                        // A Mac that was never read may have anything.
                        let isUnknown = desk.items.isUnknown
                        QuietBlock(title: isUnknown ? "Nothing read yet" : "No agents are waiting on you", text: isUnknown ? nil : working)
                    }
                }
                QuietRows(held: held, putOff: desk.putOff, later: desk.later, closed: desk.closed, handled: desk.handled, open: open) { matter in
                    acted = nil
                    Task { await bringBack(matter) }
                } reopen: { entry in
                    acted = nil
                    Task { await reopen(entry) }
                }
                .padding(.top, Space.group)
                .padding(.bottom, Space.section)
            }
        }
        .animation(.move.still(reduceMotion), value: ids)
        .following(desk)
        .navigationDestination(for: NeedsPlace.self) { place in
            switch place {
            case let .item(mac, key): ItemPage(mac: mac, key: key)
            case .handled: HandledPage()
            }
        }
        .opens($sheet) { $0.view() }
        .task(id: held.first?.ends) { await desk.watchHeld() }
        .onChange(of: ids) { old, new in
            if let entry = reopened, let matter = rows.first(where: { $0.mac === entry.mac && $0.item.ref == entry.item.ref }) {
                reopened = nil
                focus = matter.id
                return
            }
            guard let gone = acted, !new.contains(gone), let place = old.firstIndex(of: gone) else { return }
            acted = nil
            if !new.isEmpty { focus = new[min(place, new.count - 1)] }
        }
    }

    @ViewBuilder private func groups(_ rows: ArraySlice<Matter>) -> some View {
        ForEach(NeedsItem.Kind.Group.allCases, id: \.self) { group in
            let some = rows.filter { $0.item.kind.group == group }
            if !some.isEmpty {
                Text(group.rawValue).type(.bold).foregroundStyle(Palette.text)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, Space.gutter)
                    .padding(.top, Space.group)
                    .padding(.bottom, Space.inside)
                    .accessibilityAddTraits(.isHeader)
                ForEach(some) { matter in
                    NeedsRow(matter: matter, swiped: $swiped, focus: $focus) { open(matter.place) } later: {
                        acted = matter.id
                        sheet = .later(matter)
                    }
                    .transition(.opacity)
                }
            }
        }
    }

    private func open(_ place: NeedsPlace) { frame.paths[.needs, default: NavigationPath()].append(place) }

    private func bringBack(_ matter: Matter) async {
        let later = matter.item.later
        await matter.bringBack {
            focus = matter.id
            guard let later else { return }
            frame.offer(Undo(text: "“\(matter.item.headline)” is back in your list") { Task { await matter.putOff(later.again) } })
        }
    }

    private func reopen(_ entry: ClosedList.Entry) async {
        await entry.reopen { [desk = frame.desk] in
            reopened = entry
            frame.offer(Undo(text: "“\(entry.item.title)” is open again") { Task { await desk.closeAgain(entry.item, on: entry.mac) } })
        }
    }

    private var working: String? {
        let macs = frame.shown.compactMap(\.mac), count = macs.reduce(0) { $0 + $1.running.tasks }
        let hours = macs.first { $0.hours.on && !$0.hours.open }?.hours.nextOpen.flatMap { Hours.next($0) }.map { " Work hours start again \($0)." } ?? ""
        return macs.isEmpty ? nil : (count == 0 ? "None are working." : count == 1 ? "1 is working." : "\(count) are working.") + hours
    }
}

/// The most urgent one, in the header's own colour.
private struct LeadItem: View {
    static let sendID = "send"

    let matter: Matter
    let focus: AccessibilityFocusState<String?>.Binding
    let open: (NeedsPlace) -> Void
    /// The owner is about to deal with it.
    let willAct: () -> Void
    @Environment(Frame.self) private var frame
    @Environment(\.isLow) private var isLow
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            if isLow, isOpen, !matter.item.quickOptions.isEmpty {
                HStack(alignment: .top, spacing: Space.section) {
                    VStack(alignment: .leading, spacing: Space.related) {
                        what
                        notice
                        send
                    }
                    options
                }
            } else {
                what
                if isOpen {
                    if matter.item.quickOptions.isEmpty {
                        Button(matter.item.kind.opening) { open(matter.place) }.buttonStyle(.main)
                        notice
                    } else {
                        options
                        notice
                        send
                    }
                }
            }
        }
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.related)
        .padding(.bottom, Space.gutter)
        .overlay(alignment: .bottom) { MatterThread(matter: matter).offset(y: 14) }
        .padding(.bottom, matter.item.goalRef == nil ? 0 : 14)
        .modifier(Tinted(tone: matter.tone))
        .animation(.move.still(reduceMotion), value: matter.outcome)
        .animation(.move.still(reduceMotion), value: matter.isReady)
        .animation(.move.still(reduceMotion), value: matter.deed.failure)
        .onChange(of: matter.deed.doing) { _, doing in if doing != nil { willAct() } }
    }

    private var isOpen: Bool { matter.outcome == nil }

    private var what: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            StateLine(matter: matter)
            Button { open(matter.place) } label: {
                VStack(alignment: .leading, spacing: Space.inside) {
                    HStack(alignment: .lastTextBaseline, spacing: Space.inside) {
                        Text(matter.item.headline).type(.title).foregroundStyle(Palette.text)
                        LineGlyph(.go, .title).foregroundStyle(matter.tone.onTint)
                    }
                    HoldsLine(item: matter.item)
                    Text.about(nil, .plain, matter.item.project, frame.name(of: matter.mac)).type(.meta).foregroundStyle(Palette.faint)
                }
                .multilineTextAlignment(.leading)
                .frame(maxWidth: .infinity, alignment: .leading)
                .contentShape(.rect)
            }
            .buttonStyle(.plain)
            .accessibilityFocused(focus, equals: matter.id)
        }
    }

    private var options: some View {
        VStack(spacing: Space.related) {
            let options = matter.item.quickOptions
            ForEach(options.indices, id: \.self) { place in
                AnswerRow(title: options[place].label, isChosen: matter.draft.picks[0]?.contains(place) == true) { matter.choose(place, of: 0) }
            }
        }
        .disabled(matter.isOff)
    }

    private var notice: some View { DeedNotice(deed: matter.deed, isOff: matter.isOff) }

    @ViewBuilder private var send: some View {
        if matter.isReady {
            SendButtons(matter: matter)
                .padding(.bottom, Space.item)
                .id(Self.sendID)
                .padding(.bottom, -Space.item)
                .transition(.rise(reduceMotion))
        }
    }
}

/// Where the most urgent one will be.
private struct LeadSkeleton: View {
    var body: some View {
        VStack(alignment: .leading, spacing: Space.related) {
            bar(0.3, 20)
            bar(0.9, 28)
            bar(0.6, 28)
            bar(1, Size.button)
            bar(1, Size.button)
        }
        .padding(.horizontal, Space.gutter)
        .padding(.top, Space.related)
        .padding(.bottom, Space.gutter)
        .accessibilityHidden(true)
    }

    private func bar(_ share: CGFloat, _ height: CGFloat) -> some View {
        RoundedRectangle(cornerRadius: Radius.tag).fill(Palette.sunken).frame(height: height)
            .containerRelativeFrame(.horizontal, alignment: .leading) { width, _ in (width - 2 * Space.gutter) * share }
    }
}

/// One of the rest. A swipe to the left shows Later.
private struct NeedsRow: View {
    let matter: Matter
    @Binding var swiped: String?
    let focus: AccessibilityFocusState<String?>.Binding
    let open: () -> Void
    let later: () -> Void
    @Environment(Frame.self) private var frame
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    /// How far the finger has pulled it. Nil when no finger does.
    @State private var pull: CGFloat?

    private static let width: CGFloat = 96

    var body: some View {
        let kind = matter.item.kind, isOpen = swiped == matter.id, canPutOff = matter.canPutOff && !matter.isOff
        let offset = min(0, max(-Self.width, (isOpen ? -Self.width : 0) + (pull ?? 0)))
        VStack(alignment: .leading, spacing: 0) {
            Button {
                // A swipe ends on the row too.
                guard pull == nil else { return }
                if isOpen { swiped = nil } else { open() }
            } label: {
                ItemRow(matter.icon, matter.tone, title: matter.item.headline, about: about, leads: matter.outcome == nil)
            }
            .buttonStyle(.wholeRow)
            .background(Palette.surface)
            .offset(x: offset)
            .background(alignment: .trailing) { if offset < 0 { laterButton } }
            .clipped()
            .gesture(swipe(isOpen, isOn: canPutOff))
            .accessibilityFocused(focus, equals: matter.id)
            .accessibilityHint(kind.opening)
            .accessibilityActions { if canPutOff { Button("Later", action: later) } }
            DeedNotice(deed: matter.deed, isOff: matter.isOff).padding(.horizontal, Space.gutter).padding(.bottom, Space.related)
        }
        .animation(.move.still(reduceMotion), value: isOpen)
        .animation(.move.still(reduceMotion), value: matter.deed.failure)
        .animation(.recolour, value: matter.outcome)
    }

    private var about: Text {
        .about(matter.state, matter.tone, matter.outcome == nil ? matter.item.project : nil, matter.outcome == nil ? frame.name(of: matter.mac) : nil)
    }

    private var laterButton: some View {
        Button {
            swiped = nil
            later()
        } label: {
            VStack(spacing: Space.inside) {
                Glyph(.clock)
                Text("Later").type(.metaStrong)
            }
            .foregroundStyle(Palette.onStatus)
            .frame(width: Self.width)
            .frame(maxHeight: .infinity)
            .background(Tone.goal.colour)
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        .accessibilityHidden(true)
    }

    private func swipe(_ isOpen: Bool, isOn: Bool) -> SidewaysPan {
        SidewaysPan(isOn: isOn) { pull = $0 } ended: { moved in
            let shown = (isOpen ? -Self.width : 0) + moved
            withAnimation(.move.still(reduceMotion)) {
                swiped = shown < -Self.width / 2 ? matter.id : (isOpen ? nil : swiped)
                pull = nil
            }
        }
    }
}

/// A finger that goes sideways. One that goes up or down is left to the list, and a touch that became a pan never taps.
private struct SidewaysPan: UIGestureRecognizerRepresentable {
    let isOn: Bool
    let moved: (CGFloat) -> Void
    let ended: (CGFloat) -> Void

    final class Gate: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ gesture: UIGestureRecognizer) -> Bool {
            guard let pan = gesture as? UIPanGestureRecognizer else { return false }
            let speed = pan.velocity(in: pan.view)
            return abs(speed.x) > abs(speed.y) * 1.5
        }
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Gate { Gate() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let pan = UIPanGestureRecognizer()
        pan.delegate = context.coordinator
        return pan
    }

    func updateUIGestureRecognizer(_ pan: UIPanGestureRecognizer, context: Context) { pan.isEnabled = isOn }

    func handleUIGestureRecognizerAction(_ pan: UIPanGestureRecognizer, context: Context) {
        let x = pan.translation(in: pan.view).x
        switch pan.state {
        case .began, .changed: moved(x)
        case .ended: ended(x)
        case .cancelled, .failed: ended(0)
        default: break
        }
    }
}

/// Out of the way: what goes out later, what was put off or closed, and what Taskboard answered. Each is there only when it holds
/// something.
private struct QuietRows: View {
    let held: [HeldAnswer]
    let putOff: [Matter]
    let later: Together<NeedsItem>
    let closed: ClosedList
    let handled: HandledList
    let open: (NeedsPlace) -> Void
    let bringBack: (Matter) -> Void
    let reopen: (ClosedList.Entry) -> Void
    @Environment(Frame.self) private var frame
    @State private var showsHeld = false
    @State private var showsPutOff = false
    @State private var showsClosed = false
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        // One that couldn't be brought back says so, wherever it was asked.
        let isPutOffOpen = showsPutOff || putOff.contains { $0.deed.failure != nil }
        let isHeldOpen = showsHeld || held.contains { matter($0)?.deed.failure != nil }
        let shut = closed.rows, isClosedOpen = showsClosed || shut.contains { $0.deed.failure != nil }
        VStack(alignment: .leading, spacing: 0) {
            if let first = held.first {
                shelf(.question, held.allSatisfy { $0.time == first.time } ? "Going out \(first.time)" : "Going out later", held.count, isOpen: isHeldOpen) {
                    showsHeld = !isHeldOpen
                }
                if isHeldOpen {
                    ForEach(held) { answer in
                        Button { open(.item(mac: answer.mac, key: answer.item.key)) } label: {
                            HStack(spacing: Space.item) {
                                words(answer.item.headline, answer.said)
                                Glyph(.go, 16).foregroundStyle(Palette.faint)
                            }
                            .modifier(Indented())
                        }
                        .buttonStyle(.wholeRow)
                        if let matter = matter(answer) { DeedNotice(deed: matter.deed, isOff: matter.isOff).modifier(Indented()) }
                    }
                }
            }
            if !putOff.isEmpty {
                shelf(.clock, "Put off", max(putOff.count, later.total), isOpen: isPutOffOpen) { showsPutOff = !isPutOffOpen }
                if isPutOffOpen {
                    ForEach(putOff) { PutOffRow(matter: $0, bringBack: bringBack) }
                    if later.hasMore { SkeletonRows(count: 1).onAppear { Task { await later.more() } }.id(putOff.count) }
                }
            }
            if !shut.isEmpty {
                shelf(.no, "Closed today", shut.count, isOpen: isClosedOpen) { showsClosed = !isClosedOpen }
                if isClosedOpen {
                    ForEach(shut) { ClosedRow(entry: $0, reopen: reopen) }
                    if closed.list.hasMore { SkeletonRows(count: 1).onAppear { Task { await closed.list.more() } }.id(shut.count) }
                }
            }
            if handled.total > 0 {
                Button { open(.handled) } label: { line(.shield, "Handled for you", handled.total) { Glyph(.go, 16) } }.buttonStyle(.wholeRow)
            }
        }
        .animation(.move.still(reduceMotion), value: isHeldOpen)
        .animation(.move.still(reduceMotion), value: isPutOffOpen)
        .animation(.move.still(reduceMotion), value: isClosedOpen)
    }

    private func matter(_ answer: HeldAnswer) -> Matter? { frame.desk.matter(answer.mac, answer.item.key) }

    fileprivate static func words(_ title: String, _ about: String) -> some View {
        VStack(alignment: .leading, spacing: 0) {
            Text(title).type(.strong).foregroundStyle(Palette.text)
            Text(about).type(.meta).foregroundStyle(Palette.faint)
        }
        .multilineTextAlignment(.leading)
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private func words(_ title: String, _ about: String) -> some View { Self.words(title, about) }

    private func shelf(_ icon: Icon, _ title: String, _ count: Int, isOpen: Bool, toggle: @escaping () -> Void) -> some View {
        Button(action: toggle) {
            line(icon, title, count) { Glyph(.go, 16).rotationEffect(.degrees(isOpen ? 90 : 0)) }
        }
        .buttonStyle(.wholeRow)
        .accessibilityValue("\(count), \(isOpen ? "open" : "closed")")
    }

    private func line(_ icon: Icon, _ title: String, _ count: Int, @ViewBuilder end: () -> some View) -> some View {
        HStack(spacing: Space.item) {
            Glyph(icon).foregroundStyle(Palette.faint)
            Text(title).type(.body).foregroundStyle(Palette.text).frame(maxWidth: .infinity, alignment: .leading)
            Text(count, format: .number).type(.meta).foregroundStyle(Palette.faint)
            end().foregroundStyle(Palette.faint)
        }
        .padding(.horizontal, Space.gutter)
        .frame(minHeight: Size.button)
    }

    struct Indented: ViewModifier {
        func body(content: Content) -> some View {
            content.padding(.leading, Space.gutter + Size.icon + Space.item).padding(.trailing, Space.gutter).padding(.vertical, Space.related)
        }
    }
}

private struct PutOffRow: View {
    let matter: Matter
    let bringBack: (Matter) -> Void
    @State private var goal: Page<Goal>?

    var body: some View {
        let title = matter.item.headline
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.item) {
                QuietRows.words(title, matter.item.later.map { Back.line($0, goal: goal?.value?.row.name) } ?? "")
                Button("Bring back") { bringBack(matter) }.buttonStyle(.small).disabled(matter.isOff)
                    .accessibilityLabel("Bring back: \(title)")
            }
            DeedNotice(deed: matter.deed, isOff: matter.isOff)
        }
        .modifier(QuietRows.Indented())
        .onAppear { if goal == nil, let ref = matter.item.later?.afterGoal { goal = matter.mac.goal(ref) } }
    }
}

private struct ClosedRow: View {
    let entry: ClosedList.Entry
    let reopen: (ClosedList.Entry) -> Void

    var body: some View {
        let title = entry.item.title, isOff = entry.deed.doing != nil || entry.mac.isGone
        VStack(alignment: .leading, spacing: 0) {
            HStack(spacing: Space.item) {
                QuietRows.words(title, entry.item.how == .cantDo ? "An agent is looking for another way" : "Not needed")
                Button("Reopen") { reopen(entry) }.buttonStyle(.small).disabled(isOff).accessibilityLabel("Reopen: \(title)")
            }
            DeedNotice(deed: entry.deed, isOff: isOff)
        }
        .modifier(QuietRows.Indented())
    }
}

private extension View {
    /// Keeps the list to the Macs that are shown.
    func following(_ desk: NeedsDesk) -> some View { modifier(FollowingDesk(desk: desk)) }
}

private struct FollowingDesk: ViewModifier {
    let desk: NeedsDesk
    @Environment(Frame.self) private var frame

    func body(content: Content) -> some View {
        content
            .onChange(of: frame.shown.map(ObjectIdentifier.init), initial: true) { desk.follow(frame.shown) }
            // A Mac says what it can do once it's connected.
            .onChange(of: frame.shown.map { [$0.canReopen, $0.listsHeld] }) { desk.follow(frame.shown) }
    }
}
