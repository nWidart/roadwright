import SwiftUI

struct LandButton: View {
    @ObservedObject var session: Session
    let missions: Bool
    @State private var showingLand = false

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
        }
    }
}

extension MapPaths {
    var tileTokens: Int { Int(snapshot.tiles[5]) }
    var landSummary: String {
        if snapshot.unlockable.isEmpty { return "All tiles open" }
        return tileTokens == 1 ? "1 token" : "\(tileTokens) tokens"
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
    #if ORBIT_EXPLORATION
    @State private var orbit: OrbitChoice

    init(session: Session, missions: Bool) {
        self.session = session
        self.missions = missions
        _orbit = State(initialValue: OrbitChoice.load(owner: session.cloud.user?.id))
    }
    #endif

    private func grid(_ map: MapPaths) -> LandGrid {
        #if ORBIT_EXPLORATION
        let projection = orbit.enabled ? OrbitAreaGrid(angle: orbit.angle, elevation: orbit.elevation) : nil
        return LandGrid(map: map, selection: $selection, projection: projection)
        #else
        return LandGrid(map: map, selection: $selection)
        #endif
    }

    var body: some View {
        if let map = session.map {
            let compact = verticalSize == .compact
            let layout = compact ? AnyLayout(HStackLayout(spacing: 20)) : AnyLayout(VStackLayout(spacing: 18))
            ScrollView {
                layout {
                    grid(map)
                        .frame(maxWidth: compact ? 260 : 480)
                        .disabled(unlocking)
                    details(map)
                }
                .padding(16)
            }
            .scrollBounceBehavior(.basedOnSize)
            .safeAreaInset(edge: .top) {
                HStack {
                    Text("Map tiles").font(.title2.bold()).accessibilityAddTraits(.isHeader)
                    Spacer()
                    #if ORBIT_EXPLORATION
                    Button(orbit.enabled ? "2D" : "3D") { orbit.enabled.toggle() }
                        .font(.subheadline.bold()).frame(width: 44, height: 44)
                        .accessibilityLabel(orbit.enabled ? "Switch tiles to 2D" : "Switch tiles to 3D")
                        .disabled(unlocking)
                    #endif
                    Button("Done") { dismiss() }
                        .font(.subheadline.bold()).padding(.horizontal, 16)
                        .frame(minHeight: 44).background(sun, in: Capsule())
                        .disabled(unlocking)
                }
                .padding(.horizontal, 16).padding(.top, compact ? 6 : 16)
                .background(paper)
            }
            .buttonStyle(.plain).foregroundStyle(ink)
            .presentationBackground(paper).presentationCornerRadius(28)
            .presentationDragIndicator(.visible)
            .presentationDetents(compact || typeSize.isAccessibilitySize ? [.large] : [.height(640), .large])
            .interactiveDismissDisabled(unlocking)
            .onChange(of: selection) { _, next in if next != nil { session.cue(.choose) } }
        }
    }

    private func details(_ map: MapPaths) -> some View {
        let radius = Int32(map.snapshot.tiles[4])
        return VStack(alignment: .leading, spacing: 12) {
            HStack {
                Label(map.landSummary, systemImage: "square.stack.3d.up").bold()
                Spacer()
                Text("\(map.snapshot.unlocked.count / 2) owned").font(.subheadline)
            }
            if let opened, selection == nil {
                Label("Tile \(opened.name(radius: radius)) unlocked", systemImage: "checkmark.circle.fill")
                    .font(.headline)
                if let status = session.status, status.level >= 2, status.people > 0, map.townPins.count < 2 {
                    Text("Room for a second town. Open Towns & districts to plan a road link and compare jobs and visits.")
                        .font(.subheadline)
                }
            }
            if !map.snapshot.unlockable.isEmpty {
                if map.tileTokens == 0 {
                    Text(missions ? "Reach the next city level to earn a tile token."
                        : "This town has missions turned off and cannot earn more tokens.")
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
