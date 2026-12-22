import SwiftUI

private let landDanger = Color(red: 0.6, green: 0.12, blue: 0.1)

// The land of a numbered town, beside the grid: what the last action did, then
// the card of the scouted tile in the order of the web's progress/land.ts. A
// site leads to the map.
struct LandSurvey: View {
    @ObservedObject var session: Session
    let map: MapPaths
    let missions: Bool

    private var land: LandScouting { session.land }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            LandTotals(map: map)
            if let opened = session.openedLand {
                UnlockedLand(name: opened.tile.coordinates)
                if opened.swapped && session.canUndo {
                    GuideButton(label: "Undo the exchange", primary: false, action: session.undoExchange)
                        .disabled(land.busy)
                }
                if land.scout == nil { SecondTownHint(session: session, map: map) }
            }
            if let scout = land.scout {
                LandScoutCard(session: session, scout: scout).id(scout.tile)
            } else {
                if let site = land.guide {
                    LandNotice(title: site.model, text: site.hint) {
                        GuideButton(label: "Show on the map", primary: true) { session.locate(site) }
                    }
                }
                if !map.snapshot.unlockable.isEmpty {
                    Text("Tap a + to scout the land next to your town.")
                }
            }
            if map.tileTokens == 0 && !map.snapshot.unlockable.isEmpty {
                NoTokens(map: map, missions: missions)
            }
        }
        .fixedSize(horizontal: false, vertical: true)
        .font(.subheadline)
    }
}

struct LandTotals: View {
    let map: MapPaths
    @Environment(\.dynamicTypeSize) private var typeSize

    var body: some View {
        // The largest text sizes leave no room side by side.
        let large = typeSize.isAccessibilitySize
        (large ? AnyLayout(VStackLayout(alignment: .leading)) : AnyLayout(HStackLayout())) {
            Label(map.landSummary, systemImage: "square.stack.3d.up").bold()
            if !large { Spacer() }
            Text("\(map.snapshot.unlocked.count / 2) owned").font(.subheadline)
        }
    }
}

struct UnlockedLand: View {
    let name: String

    var body: some View {
        Label("Tile \(name) unlocked", systemImage: "checkmark.circle.fill").font(.headline)
    }
}

struct SecondTownHint: View {
    @ObservedObject var session: Session
    let map: MapPaths

    var body: some View {
        if let status = session.status, status.level >= 2, status.people > 0, map.townPins.count < 2 {
            Text("Room for a second town. Open Towns & districts to plan a road link and compare jobs and visits.")
                .font(.subheadline)
        }
    }
}

struct NoTokens: View {
    let map: MapPaths
    let missions: Bool

    var body: some View {
        if !missions {
            Text("This town has missions turned off and cannot earn more tokens.")
        } else if map.snapshot.landDebt.isEmpty {
            Text("Reach the next city level to earn a tile token.")
        } else {
            Text(map.snapshot.landDebt)
        }
    }
}

private struct LandScoutCard: View {
    @ObservedObject var session: Session
    let scout: LandScout
    @AccessibilityFocusState private var heard: Bool
    @State private var exchanging = false

    private var land: LandScouting { session.land }

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(scout.title).font(.headline).accessibilityAddTraits(.isHeader).accessibilityFocused($heard)
            if !land.refusal.isEmpty {
                Text(land.refusal).bold().foregroundStyle(landDanger)
            }
            if let relief = scout.relief {
                LandNotice(title: relief.title, text: relief.text) {
                    GuideButton(label: relief.button, primary: true) { session.changeLand(.advance, on: scout) }
                        .disabled(land.busy)
                }
            }
            // An older map may offer one mine and no survey.
            if !scout.balance.isEmpty { survey }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(14).catalogueCard(false)
        .task {
            // VoiceOver stays on the tile until the card has its place.
            try? await Task.sleep(for: .milliseconds(300))
            if !Task.isCancelled { heard = true }
        }
        .onChange(of: land.refusal) { _, refusal in
            if !refusal.isEmpty { AccessibilityNotification.Announcement(refusal).post() }
        }
    }

    @ViewBuilder private var survey: some View {
        LandRow(title: "Nearby terrain", note: scout.terrain)
        VStack(alignment: .leading, spacing: 0) {
            LandRow(title: "Verified sites", note: scout.sitesNote)
            ForEach(scout.sites.indices, id: \.self) { index in
                let site = scout.sites[index]
                Button { session.locate(site) } label: {
                    HStack(spacing: 10) {
                        Image(systemName: "scope").font(.body.bold())
                        VStack(alignment: .leading, spacing: 1) {
                            Text(site.model).bold()
                            Text(site.note).font(.footnote)
                        }
                        .frame(maxWidth: .infinity, alignment: .leading)
                        Image(systemName: "chevron.right").font(.caption.bold())
                    }
                    .multilineTextAlignment(.leading)
                    .padding(.vertical, 4).frame(minHeight: 44).contentShape(Rectangle())
                }
                .accessibilityLabel("\(site.model), \(site.note)")
                .accessibilityHint("Show on the map")
            }
        }
        if let warning = scout.warning {
            LandNotice(title: warning.title, text: warning.text) {
                GuideButton(label: warning.button, primary: true) {
                    session.scoutLand(LandTile(x: warning.x, y: warning.y))
                }
                .disabled(land.busy)
            }
        }
        if !scout.swaps.isEmpty { exchange }
        Text(scout.balance)
        if !scout.unlock.isEmpty {
            let risky = scout.warning != nil
            Button { session.changeLand(.buy, on: scout) } label: {
                Text(scout.unlock).bold().multilineTextAlignment(.center)
                    .foregroundStyle(risky ? landDanger : ink)
                    .padding(.horizontal, 14).padding(.vertical, 8)
                    .frame(maxWidth: .infinity, minHeight: 48)
                    .background(risky ? landDanger.opacity(0.12) : sun, in: RoundedRectangle(cornerRadius: 24))
                    .contentShape(Rectangle())
            }
            .buttonStyle(CardPress())
            .disabled(land.busy)
        }
    }

    private var exchange: some View {
        VStack(alignment: .leading, spacing: 8) {
            Button { exchanging.toggle() } label: {
                HStack {
                    Text("Exchange an empty outer tile").bold().multilineTextAlignment(.leading)
                    Spacer()
                    Image(systemName: exchanging ? "chevron.up" : "chevron.down").font(.caption.bold())
                }
                .frame(minHeight: 44).contentShape(Rectangle())
            }
            .accessibilityValue(exchanging ? "Expanded" : "Collapsed")
            if exchanging {
                ForEach(scout.swaps, id: \.label) { swap in
                    GuideButton(label: swap.label, primary: false) { session.changeLand(.exchange(swap), on: scout) }
                        .disabled(land.busy)
                }
            }
        }
    }
}

// A name with what there is to say about it, on one line if there is room.
private struct LandRow: View {
    let title: String
    let note: String

    var body: some View {
        ViewThatFits(in: .horizontal) {
            HStack {
                Text(title).bold()
                Spacer(minLength: 12)
                Text(note)
            }
            VStack(alignment: .leading, spacing: 2) {
                Text(title).bold()
                Text(note)
            }
        }
        .accessibilityElement(children: .combine)
    }
}

// A warning or an offer, with the button that answers it.
private struct LandNotice<Action: View>: View {
    let title: String
    let text: String
    @ViewBuilder let action: Action

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(title).font(.headline)
            Text(text)
            action
        }
        .frame(maxWidth: .infinity, alignment: .leading).padding(12)
        .background(sun.opacity(0.28), in: RoundedRectangle(cornerRadius: 16))
    }
}

// What to do with the site that the map shows, and the way back to the tile it
// was found on. The mark stays for the street tool, without this card.
struct LandSiteCard: View {
    @ObservedObject var session: Session
    let site: LandSite
    let back: () -> Void
    @Environment(\.verticalSizeClass) private var height
    @AccessibilityFocusState private var heard: Bool

    var body: some View {
        HStack(alignment: .top, spacing: 0) {
            words
            Button(action: session.hideSite) {
                Image(systemName: "xmark").bold().frame(width: 44, height: 44).contentShape(Rectangle())
            }
            .accessibilityLabel("Hide the site")
        }
        .buttonStyle(.plain)
        .padding(.leading, 14).padding(6)
        .background(paper, in: RoundedRectangle(cornerRadius: 22))
        .shadow(color: ink.opacity(0.22), radius: 5, y: 2)
        .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { session.showSite(beside: $0) }
        .onDisappear { session.showSite(beside: nil) }
        .padding(.horizontal, 8)
        // On a phone on its side the site shows beside the card.
        .containerRelativeFrame(.horizontal) { width, _ in
            min(370, height == .compact ? width * 0.46 : width)
        }
        .frame(maxWidth: .infinity, alignment: height == .compact ? .trailing : .center)
        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
        .task(id: site) {
            try? await Task.sleep(for: .milliseconds(700))
            if !Task.isCancelled { heard = true }
        }
    }

    private var words: some View {
        VStack(alignment: .leading, spacing: 8) {
            VStack(alignment: .leading, spacing: 2) {
                Text(site.model).font(.subheadline.bold())
                Text(site.hint).font(.footnote)
            }
            .accessibilityElement(children: .combine)
            .accessibilityHint("Site on the map")
            .accessibilityAction(named: "Show on the map") { session.locate(site) }
            .accessibilityFocused($heard)
            GuideButton(label: session.land.scout.map { "Back to \($0.title.lowercased())" } ?? "Map tiles",
                        primary: false, action: back)
                .font(.subheadline)
        }
        .fixedSize(horizontal: false, vertical: true)
        .frame(maxWidth: .infinity, alignment: .leading)
        .padding(.vertical, 8)
    }
}
