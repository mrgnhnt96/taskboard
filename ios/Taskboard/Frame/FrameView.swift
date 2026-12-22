import SwiftUI

/// The whole app: the tabs, what's over them, and connecting a Mac when there is none.
struct FrameView: View {
    @Bindable var frame: Frame
    @Environment(\.isLow) private var isLow
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var dock: CGFloat = 0

    var body: some View {
        GeometryReader { space in
            let edges = space.safeAreaInsets
            ZStack(alignment: .bottom) {
                if !frame.macs.all.isEmpty {
                    tabs(edges).accessibilityHidden(frame.isMenuOpen || frame.connecting != nil)
                }
                if frame.isMenuOpen {
                    NewMenu(frame: frame, edges: edges).ignoresSafeArea().transition(.opacity)
                }
                if let flow = frame.connecting {
                    ConnectScreen(flow: flow, edges: edges) { withAnimation(.move.still(reduceMotion)) { frame.endConnecting() } }
                        .id(ObjectIdentifier(flow))
                        .transition(reduceMotion ? .opacity : .move(edge: .bottom))
                }
            }
        }
        .background(Palette.surface)
        .animation(.move.still(reduceMotion), value: frame.connecting.map(ObjectIdentifier.init))
        .sheet(item: $frame.sheet) { sheet in
            switch sheet {
            case .macs: MacsSheet()
            case .reach: ReachSheet()
            }
        }
        .fullScreenCover(item: $frame.composing) { ComposerView(composer: $0) }
        .environment(frame)
        .tint(Palette.link)
        // The last Mac was removed.
        .onChange(of: frame.macs.all.isEmpty) { _, isEmpty in if isEmpty, !frame.macs.isLocked, frame.connecting == nil { frame.connect() } }
        #if DEBUG
        .onOpenURL { frame.open($0) }
        #endif
    }

    private func tabs(_ edges: EdgeInsets) -> some View {
        TabView(selection: Binding { frame.tab } set: { frame.go(to: $0) }) {
            ForEach(TabPlace.allCases) { tab in
                Tab(value: tab) {
                    NavigationStack(path: Binding { frame.paths[tab] ?? NavigationPath() } set: { frame.paths[tab] = $0 }) {
                        overTabs(page(tab), edges)
                            .navigationDestination(for: Place.self) { opened($0) }
                            .navigationDestination(for: ReleaseRoute.self) { ReleasePage(route: $0) }
                            .navigationDestination(for: CutRoute.self) { CutPage(route: $0) }
                            .navigationDestination(for: MacRoute.self) { route in
                                switch route {
                                case .all: MacsPage()
                                case let .one(id): MacPage(id: id)
                                }
                            }
                            .navigationDestination(for: PlanPlace.self) { PlanPage(place: $0) }
                            .navigationDestination(for: IdeaPlace.self) { IdeaPage(place: $0) }
                            .navigationDestination(for: WorkPlace.self) { WorkScreen(mac: $0.mac, page: $0.page) }
                            .navigationDestination(for: LongList.self) { list in
                                switch list {
                                case .backlog: overTabs(BacklogPage(), edges)
                                case let .search(from): SearchPage(from: from).toolbarVisibility(.hidden, for: .navigationBar)
                                }
                            }
                    }
                    .toolbarVisibility(.hidden, for: .tabBar)
                }
            }
        }
        .overlay(alignment: .bottom) {
            if frame.showsTabs {
                TabDock(frame: frame, edges: edges)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { dock = $0 }
                    .frame(maxHeight: .infinity, alignment: .bottom)
                    .ignoresSafeArea()
            }
        }
        .animation(.move.still(reduceMotion), value: frame.undos.map(\.id))
    }

    /// What a notification was tapped for.
    @ViewBuilder private func opened(_ place: Place) -> some View {
        switch place.spot {
        case let .needs(key): ItemPage(mac: place.mac, key: key, alert: place).id(place)
        case let .goalPlan(id): PlanPage(place: PlanPlace(mac: place.mac, what: .plan(id)))
        case let .goal(ref): WorkScreen(mac: place.mac, page: .goal(ref)).id(place)
        default: PlaceScreen(place: place)
        }
    }

    /// A list the tabs float over.
    private func overTabs(_ list: some View, _ edges: EdgeInsets) -> some View {
        list.safeAreaPadding(.trailing, isLow ? TabDock.rail(edges) : 0)
            .safeAreaPadding(.bottom, isLow ? 0 : max(0, dock - edges.bottom))
            .toolbarVisibility(.hidden, for: .navigationBar)
    }

    @ViewBuilder private func page(_ tab: TabPlace) -> some View {
        switch tab {
        case .needs: NeedsTab()
        case .goals: GoalsTab()
        case .ideas: IdeasTab()
        case .releases: ReleasesTab()
        }
    }
}
