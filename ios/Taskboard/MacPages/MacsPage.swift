import SwiftUI

/// Every connected Mac: how it's reached, and what it's doing.
struct MacsPage: View {
    @Environment(Frame.self) private var frame

    var body: some View {
        let macs = frame.macs.all, lost = Lost.about(macs.map(\.reading), offersTailscale: frame.offersTailscale)
        DetailPage("Macs", refresh: { frame.tryAgain(macs.map(\.id)) }) {
            PageHead(title: "Macs")
        } content: {
            ForEach(lost) { LostBanner(lost: $0, tone: .plain) }
            ForEach(macs) { mac in
                let isDown = mac.isGone
                Button { frame.push(MacRoute.one(mac.id)) } label: {
                    ItemRow(
                        isDown ? .off : .mac, isDown && !mac.reading.isAway ? .failed : .idle, title: mac.name, about: Text(mac.how), leads: true
                    ) {
                        if !isDown, let one = mac.mac {
                            VStack(alignment: .leading, spacing: 0) {
                                Text(one.work)
                                if let hot = one.hotUsage { Text(hot).foregroundStyle(Tone.failed.colour) }
                            }
                            .type(.meta)
                            .foregroundStyle(Palette.faint)
                            .padding(.top, -Space.related)
                        }
                    }
                }
                .buttonStyle(.wholeRow)
            }
        } foot: {
            Button { frame.connect() } label: {
                HStack(spacing: Space.related) {
                    Glyph(.plus)
                    Text(macs.count > 1 ? "Connect a Mac" : "Connect another Mac")
                }
            }
            .buttonStyle(.quiet)
        }
    }
}
