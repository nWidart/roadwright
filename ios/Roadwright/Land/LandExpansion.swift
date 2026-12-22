import SwiftUI

struct LandButton: View {
    @ObservedObject var session: Session
    let missions: Bool
    @State private var showingLand = false
    @Environment(\.dismiss) private var dismiss

    var body: some View {
        if let map = session.map, map.snapshot.tiles[0] == 1 {
            Button { showingLand = true } label: {
                HStack {
                    Label("Map tiles", systemImage: "square.grid.3x3.square").bold()
                    Spacer()
                    Text(map.landSummary).font(.subheadline)
                    Image(systemName: "chevron.right").font(.caption.bold())
                }
                .padding(14).catalogueCard(false).contentShape(Rectangle())
            }
            .sheet(isPresented: $showingLand) {
                LandExpansion(session: session, missions: missions)
            }
            // A site shows on the map, so put this sheet away too.
            .onChange(of: session.landSite) { _, site in if site != nil { dismiss() } }
        }
    }
}

struct LandExpansion: View {
    @ObservedObject var session: Session
    let missions: Bool
    @State private var selection: LandTile?
    @State private var unlocking = false
    @State private var opened: LandTile?
    @Environment(\.dismiss) private var dismiss
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.verticalSizeClass) private var verticalSize
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var orbit: OrbitChoice
    @State private var detent = PresentationDetent.height(640)

    init(session: Session, missions: Bool) {
        self.session = session
        self.missions = missions
        _orbit = State(initialValue: OrbitChoice.load(owner: session.cloud.user?.id))
    }

    private func grid(_ map: MapPaths) -> LandGrid {
        let projection = orbit.enabled ? OrbitAreaGrid(angle: orbit.angle, elevation: orbit.elevation) : nil
        guard scouting else { return LandGrid(map: map, selection: $selection, projection: projection) }
        let picked = Binding(get: { session.land.scout?.tile }) { tile in
            // The tile of the open card closes it.
            if let tile = tile ?? session.land.scout?.tile { session.scoutLand(tile) }
        }
        return LandGrid(map: map, selection: picked, projection: projection, scouting: true,
                        swaps: Set(session.land.scout?.swaps.map { LandTile(x: $0.x, y: $0.y) } ?? []))
    }

    private var scouting: Bool { session.land.scouts == true }
    private var busy: Bool { unlocking || session.land.busy }

    var body: some View {
        if let map = session.map {
            let compact = verticalSize == .compact
            let layout = compact && !typeSize.isAccessibilitySize ? AnyLayout(HStackLayout(spacing: 20)) : AnyLayout(VStackLayout(spacing: 18))
            ScrollViewReader { scroll in
                ScrollView {
                    layout {
                        grid(map)
                            .frame(maxWidth: compact ? 340 : 480)
                            .disabled(busy)
                        if scouting {
                            LandSurvey(session: session, map: map, missions: missions)
                                .frame(maxWidth: 480, alignment: .leading)
                        } else if session.land.scouts != nil {
                            details(map)
                        }
                    }
                    .padding(16)
                }
                .scrollBounceBehavior(.basedOnSize)
                .onChange(of: session.land.scout?.tile) { _, tile in
                    if let tile { show(tile, in: scroll, compact: compact) }
                }
                .task {
                    // Back from a site on the map, at the card of its tile.
                    if let tile = session.land.scout?.tile { show(tile, in: scroll, compact: compact) }
                }
            }
            .safeAreaInset(edge: .top) {
                HStack {
                    Text("Map tiles").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    Spacer()
                    Button(orbit.enabled ? "2D" : "3D") { orbit.enabled.toggle() }
                        .font(.subheadline.bold()).frame(width: 44, height: 44).dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                        .accessibilityLabel(orbit.enabled ? "Switch tiles to 2D" : "Switch tiles to 3D")
                        .disabled(busy)
                    Button("Done") { dismiss() }
                        .font(.subheadline.bold()).padding(.horizontal, 16)
                        .frame(minHeight: 44).background(sun, in: Capsule())
                        .disabled(busy)
                }
                .padding(.horizontal, 16).padding(.top, compact ? 6 : 16)
                .background(paper)
            }
            .buttonStyle(.plain).foregroundStyle(ink)
            .presentationBackground(paper).presentationCornerRadius(28)
            .presentationDragIndicator(.visible)
            .presentationDetents(compact || typeSize.isAccessibilitySize ? [.large] : [.height(640), .large],
                                 selection: $detent)
            .interactiveDismissDisabled(busy)
            .onAppear(perform: session.openLand)
            .onDisappear(perform: session.closeLand)
            .onChange(of: session.landSite) { _, site in if site != nil { dismiss() } }
            .onChange(of: session.error) { _, error in if error != nil { dismiss() } }
            .onChange(of: selection) { _, next in if next != nil { session.cue(.choose) } }
        }
    }

    private func show(_ tile: LandTile, in scroll: ScrollViewProxy, compact: Bool) {
        detent = .large
        // Start at the name of a card that may be taller than the screen.
        let anchor: UnitPoint = compact || typeSize.isAccessibilitySize ? .top : .bottom
        withAnimation(reduceMotion ? nil : .snappy(duration: 0.25)) { scroll.scrollTo(tile, anchor: anchor) }
    }

    private func details(_ map: MapPaths) -> some View {
        let radius = Int32(map.snapshot.tiles[4])
        return VStack(alignment: .leading, spacing: 12) {
            LandTotals(map: map)
            if let opened, selection == nil {
                UnlockedLand(name: opened.name(radius: radius))
                SecondTownHint(session: session, map: map)
            }
            if !map.snapshot.unlockable.isEmpty {
                if map.tileTokens == 0 {
                    NoTokens(map: map, missions: missions)
                } else if let selection {
                    Text("Unlocking land is permanent.").font(.subheadline)
                    Button {
                        unlock(selection, in: map)
                    } label: {
                        Text("Unlock \(selection.name(radius: radius)) · 1 token").bold()
                            .frame(maxWidth: .infinity, minHeight: 48).background(sun, in: Capsule())
                    }
                    .disabled(unlocking)
                } else {
                    Text("Tap a + to choose land next to your town.")
                }
            }
        }
        .frame(maxWidth: 480, alignment: .leading)
    }

    private func unlock(_ tile: LandTile, in map: MapPaths) {
        unlocking = true
        session.unlockTile(x: tile.x, y: tile.y, in: map)
        Task {
            await session.waitForInput()
            unlocking = false
            selection = nil
            if session.error != nil {
                dismiss()
            } else if let current = session.map, LandTile.tiles(current.snapshot.unlocked).contains(tile) {
                opened = tile
            }
        }
    }
}
