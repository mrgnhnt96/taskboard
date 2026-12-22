import SwiftUI

/// The tabs and New, floating at the bottom, or in a rail at the right of an iPhone on its side.
struct TabDock: View {
    let frame: Frame
    let edges: EdgeInsets
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    /// How much of the right side the rail takes from a page.
    static func rail(_ edges: EdgeInsets) -> CGFloat { max(Space.gutter, edges.trailing) + 84 - edges.trailing - Space.gutter }

    var body: some View {
        if isLow {
            HStack(alignment: .bottom, spacing: Space.gutter) {
                ZStack { undo }.frame(maxWidth: .infinity)
                VStack(alignment: .trailing, spacing: Space.related) {
                    tabs(VStackLayout(spacing: 0), radius: Radius.sheet).frame(width: 68)
                    NewButton(isOpen: false) { open() }
                }
            }
            .padding(.leading, max(Space.gutter, edges.leading))
            .padding(.trailing, max(Space.gutter, edges.trailing))
            .padding(.bottom, max(Space.item, edges.bottom))
        } else {
            VStack(alignment: .trailing, spacing: Space.related) {
                undo
                if isLargest {
                    NewButton(isOpen: false) { open() }
                    tabs(HStackLayout(spacing: 0), radius: 34)
                } else {
                    HStack(spacing: Space.related) {
                        tabs(HStackLayout(spacing: 0), radius: 34)
                        NewButton(isOpen: false) { open() }
                    }
                }
            }
            .frame(maxWidth: Size.bar)
            .padding(.top, Space.related)
            .padding(.horizontal, Space.gutter)
            .padding(.bottom, max(Space.item, edges.bottom - Space.related))
            .frame(maxWidth: .infinity)
            .background {
                LinearGradient(
                    stops: [.init(color: Palette.surface.opacity(0), location: 0), .init(color: Palette.surface.opacity(0.78), location: 1)],
                    startPoint: .top, endPoint: .bottom
                )
                .allowsHitTesting(false)
            }
        }
    }

    @ViewBuilder private var undo: some View {
        if let undo = frame.undos.last {
            UndoBar(undo: undo) { withAnimation(.move.still(reduceMotion)) { frame.drop(undo) } }
                .id(undo.id)
                .transition(.rise(reduceMotion))
        }
    }

    private func tabs(_ layout: some Layout, radius: CGFloat) -> some View {
        let shape = RoundedRectangle(cornerRadius: radius)
        return layout {
            ForEach(TabPlace.allCases) { tab in
                TabButton(tab: tab, isCurrent: tab == frame.tab, count: tab == .needs ? frame.needs : 0, isLow: isLow) {
                    if tab != frame.tab { Haptic.choose.play() }
                    frame.go(to: tab)
                }
            }
        }
        .padding(Space.inside)
        .background(Palette.raised.opacity(0.88), in: shape)
        .background(.ultraThinMaterial, in: shape)
        .overlay { shape.strokeBorder(Palette.divider) }
        .shadow(color: Palette.media.opacity(0.18), radius: 12, y: 8)
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Tabs")
    }

    private func open() {
        Haptic.press.play()
        withAnimation(.spring.still(reduceMotion)) { frame.isMenuOpen = true }
    }
}

private struct TabButton: View {
    let tab: TabPlace
    let isCurrent: Bool
    let count: Int
    let isLow: Bool
    let go: () -> Void

    var body: some View {
        Button(action: go) {
            VStack(spacing: 2) {
                Glyph(tab.icon)
                Text(tab.title).type(isCurrent ? .tabCurrent : .tab).lineLimit(1).minimumScaleFactor(0.7)
            }
            .padding(.horizontal, 2)
            .foregroundStyle(isCurrent ? Palette.text : Palette.faint)
            .frame(maxWidth: .infinity, minHeight: isLow ? 48 : Size.button)
            .background(isCurrent ? Palette.sunken : .clear, in: .rect(cornerRadius: isLow ? Radius.control : 30))
            .overlay(alignment: .top) {
                if count > 0 {
                    Text(count, format: .number)
                        .font(.custom(TypeStyle.tabCurrent.face, fixedSize: 11))
                        .foregroundStyle(Palette.onStatus)
                        .padding(.horizontal, Space.inside)
                        .frame(minWidth: 18, minHeight: 18)
                        .background(Tone.needs.colour, in: .capsule)
                        .fixedSize()
                        .offset(x: 13, y: 2)
                }
            }
            .contentShape(.rect)
        }
        .buttonStyle(.plain)
        // The bar has room for so much. Holding a finger on a tab shows it large, as in Apple's own bar.
        .dynamicTypeSize(...(isLow ? .xLarge : .xxLarge))
        .accessibilityShowsLargeContentViewer {
            Text(tab.title)
        }
        .accessibilityLabel(count > 0 ? "\(tab.title), \(count) \(count == 1 ? "item" : "items")" : tab.title)
        .accessibilityAddTraits(isCurrent ? [.isSelected] : [])
    }
}

struct NewButton: View {
    let isOpen: Bool
    let press: () -> Void
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Button(action: press) {
            Glyph(.plus, 28)
                .rotationEffect(.degrees(isOpen ? 45 : 0))
                .foregroundStyle(Palette.onPrimary)
                .frame(width: Size.new, height: Size.new)
                .contentShape(.circle)
        }
        .buttonStyle(Round())
        .accessibilityLabel(isOpen ? "Close" : "New")
    }

    private struct Round: ButtonStyle {
        func makeBody(configuration: Configuration) -> some View {
            configuration.label
                .background(configuration.isPressed ? Palette.primaryPressed : Palette.primary, in: .circle)
                .shadow(color: Palette.media.opacity(0.24), radius: 12, y: 8)
                .modifier(Pressed(configuration.isPressed, scale: 0.94))
        }
    }
}

/// What New makes, over everything. It grows out of the button.
struct NewMenu: View {
    let frame: Frame
    let edges: EdgeInsets
    @Environment(\.isLow) private var isLow
    @Environment(\.isLargest) private var isLargest
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var isTurned = false
    @AccessibilityFocusState private var focus: NewThing?

    var body: some View {
        ZStack(alignment: .bottomTrailing) {
            Palette.media.opacity(0.45).contentShape(.rect).onTapGesture(perform: close).accessibilityHidden(true)
            VStack(alignment: .trailing, spacing: Space.item) {
                ViewThatFits(in: .vertical) {
                    list
                    ScrollView { list }
                }
                .fixedSize(horizontal: true, vertical: false)
                .background(Palette.raised, in: .rect(cornerRadius: Radius.sheet))
                .clipShape(.rect(cornerRadius: Radius.sheet))
                .transition(reduceMotion ? .opacity : .scale(scale: 0.4, anchor: .bottomTrailing).combined(with: .opacity))
                NewButton(isOpen: isTurned, press: close)
            }
            .padding(.top, edges.top + Space.group)
            .padding(.trailing, max(Space.gutter, edges.trailing))
            .padding(.bottom, bottom)
        }
        .onAppear {
            withAnimation(.spring.still(reduceMotion)) { isTurned = true }
            focus = .task
        }
        .accessibilityElement(children: .contain)
        .accessibilityAddTraits(.isModal)
        .accessibilityAction(.escape, close)
    }

    /// Right over the button that opened it.
    private var bottom: CGFloat {
        if isLow { return max(Space.item, edges.bottom) }
        // At the largest text it's above the tabs.
        return max(Space.item, edges.bottom - Space.related) + (isLargest ? Size.button + Space.inside * 2 + Space.related : 0)
    }

    private var list: some View {
        VStack(alignment: .leading, spacing: 0) {
            ForEach(NewThing.allCases) { thing in
                Button {
                    close()
                    frame.write(thing)
                } label: {
                    HStack(spacing: Space.item) {
                        Glyph(thing.icon).foregroundStyle(Palette.faint)
                        Text(thing.title).type(.strong).foregroundStyle(Palette.text)
                        if frame.drafts[thing].hasWords {
                            Spacer(minLength: Space.gutter)
                            Text("Draft").type(.meta).foregroundStyle(Palette.faint)
                        }
                    }
                    .padding(.horizontal, Space.gutter)
                    .frame(minWidth: 220, minHeight: Size.button, alignment: .leading)
                }
                .buttonStyle(.wholeRow)
                .accessibilityFocused($focus, equals: thing)
            }
        }
        .padding(.vertical, Space.related)
    }

    private func close() { withAnimation(.move.still(reduceMotion)) { frame.isMenuOpen = false } }
}
