import SwiftUI
import UniformTypeIdentifiers

@main
struct RoadwrightApp: App {
    var body: some Scene { WindowGroup { PlayView() } }
}

let ink = Color(red: 0.17, green: 0.2, blue: 0.31)
let paper = Color(red: 1, green: 0.99, blue: 0.96)
let sun = Color(red: 1, green: 0.85, blue: 0.30)

extension View {
    fileprivate func control(_ active: Bool = false) -> some View {
        font(.subheadline.bold()).frame(minWidth: 44, minHeight: 44)
            .background(active ? sun : .clear, in: Capsule())
            .contentShape(Rectangle())
    }
}

struct PlayView: View {
    #if ZOOM_BENCHMARK
    @StateObject private var session = Session(store: TownStore(directory: URL.temporaryDirectory.appendingPathComponent(UUID().uuidString)))
    #else
    @StateObject private var session = Session()
    #endif
    @StateObject private var gameFeedback = GameFeedback()
    private enum MenuSheet: Hashable, Identifiable {
        case settings, towns(TownPage)
        var id: Self { self }
    }

    @State private var menuSheet: MenuSheet?
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var importing = false
    @State private var exporting = false
    private enum OverviewPage: Identifiable {
        case town, traffic
        var id: Self { self }
    }

    @State private var overview: OverviewPage?
    @State private var goals = false
    @State private var layers = false
    @State private var catalogue = false
    @State private var roads = false
    @State private var roadGroup: UInt32 = 0
    @State private var bothWays = true
    @State private var category: UInt32 = 0
    @State private var afterLibrary: (() -> Void)?
    @State private var exportName = "Roadwright"

    private var sheetOpen: Bool {
        roads || catalogue || overview != nil || goals || layers || menuSheet != nil
    }

    var body: some View {
        ZStack(alignment: .bottom) {
            TownSurface(session: session).ignoresSafeArea()
            VStack(spacing: 6) {
                if session.loading {
                    ProgressView().padding(8).background(paper, in: Circle())
                } else if !sheetOpen, let reward = session.visibleReward {
                    RewardBanner(reward: reward)
                        .task(id: reward.level) {
                            try? await Task.sleep(for: .seconds(5))
                            if !Task.isCancelled { session.reward = nil }
                        }
                } else if !sheetOpen, let notice = session.visibleDay {
                    DailyBanner(session: session, notice: notice).id(notice.id)
                } else if !sheetOpen, let sample = session.visibleCommutes {
                    CommuteBanner(sample: sample) {
                        session.commutes = .dismissed
                        overview = .traffic
                    } dismiss: {
                        session.commutes = .dismissed
                    }
                } else if session.bar == .buses {
                    BusHint(session: session)
                } else if session.bar == .clipboard {
                    ClipboardHint(session: session)
                } else if session.drawing
                    && (session.start == nil || session.preview != nil || session.notice != nil)
                {
                    feedback.font(.caption.bold()).multilineTextAlignment(.center)
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .background(paper, in: Capsule())
                        .frame(maxWidth: 288).allowsHitTesting(false)
                }
                if let detail = session.inspector.detail {
                    InspectionSheet(session: session, detail: detail)
                } else if let heart = session.letters.reading {
                    ThanksCard(session: session, heart: heart)
                }
                if session.bar == .menu && session.map != nil {
                    Button {
                        session.cue(.tool)
                        session.planningAreas = true
                    } label: {
                        Label("Towns & districts", systemImage: "map.fill")
                            .padding(.horizontal, 16).control().background(paper, in: Capsule())
                    }
                    .buttonStyle(.plain)
                }
                toolbar
            }
            .padding(.bottom, 6)
            .animation(reduceMotion ? nil : .snappy(duration: 0.2), value: session.bar)
        }
        .overlay(alignment: .top) {
            VStack(spacing: 0) {
                if let status = session.status, !session.loading {
                    HStack(spacing: 4) {
                        if let level = session.visibleLevel, let map = session.map {
                            LevelButton(session: session, level: level) { goals = true }
                                .id(ObjectIdentifier(map))
                        }
                        Spacer(minLength: 0)
                        TownBalance(status: status, sandbox: session.sandbox, editing: session.drawing)
                    }
                    // Let the taller label set the height of both capsules.
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 420)
                    .padding(.horizontal, 10).padding(.top, 6)
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .buttonStyle(.plain)
                    .compositingGroup()
                    .shadow(color: ink.opacity(0.20), radius: 4, y: 2)
                }
                if let overlay = session.overlay, !session.drawing {
                    LayerKey(session: session, overlay: overlay).id(overlay.layer)
                }
            }
        }
        .foregroundStyle(ink)
        .tint(ink)
        .monospacedDigit()
        #if !ZOOM_BENCHMARK
        .modifier(FeedbackLifecycle(session: session, feedback: gameFeedback))
        #else
        .allowsHitTesting(false)
        #endif
        .task {
            #if ZOOM_BENCHMARK
            try! await ZoomBenchmark().run(session)
            #else
            session.cloud.start(session)
            if session.map == nil { session.load(.resume) }
            #endif
        }
        .task(id: session.playing ? session.speed : nil) { await session.play() }
        .onChange(of: phase) { _, phase in
            session.sceneActive = phase == .active
            if phase != .active {
                session.cloud.cancelRestore()
                session.playing = false
                session.save()
            } else {
                session.cloud.sync(session)
            }
        }
        .sheet(isPresented: Binding(
            get: { session.junction.panel != nil },
            set: { if !$0 { session.junction.panel = nil } }
        )) {
            JunctionPanel(session: session)
        }
        .sheet(isPresented: Binding(
            get: { session.transit.page != nil },
            set: { if !$0 { session.transit.page = nil } }
        )) {
            BusManager(session: session)
        }
        .fullScreenCover(isPresented: $session.planningAreas) {
            AreaScreen(session: session)
        }
        .sheet(item: $overview) { page in
            TownOverview(session: session, trafficFirst: page == .traffic)
        }
        .sheet(isPresented: $goals) {
            TownOverview(session: session, goalsOnly: true)
        }
        .onChange(of: sheetOpen) { _, open in
            if open { session.cue(.tool) }
        }
        .sheet(isPresented: $roads) {
            RoadCatalogue(session: session, category: $roadGroup, bothWays: $bothWays)
        }
        .sheet(isPresented: $catalogue) {
            BuildingCatalogue(session: session, category: $category)
        }
        .sheet(
            item: $menuSheet,
            onDismiss: {
                afterLibrary?()
                afterLibrary = nil
            }
        ) { sheet in
            switch sheet {
            case .settings:
                GameSettings(session: session, feedback: gameFeedback) {
                    menuSheet = .towns(.cloud)
                }
            case .towns(let page): towns(page)
            }
        }
        .fileImporter(isPresented: $importing, allowedContentTypes: [.json]) { result in
            switch result {
            case .success(let url): session.load(.file(url))
            case .failure(let error): session.error = error.localizedDescription
            }
        }
        .onChange(of: session.document != nil) { _, ready in exporting = ready }
        .fileExporter(
            isPresented: $exporting, document: session.document, contentType: .json,
            defaultFilename: exportName
        ) { result in
            session.document = nil
            if case .failure(let error) = result { session.error = error.localizedDescription }
        }
        .onChange(of: exporting) { _, shown in if !shown { session.document = nil } }
        .alert(
            "Roadwright",
            isPresented: Binding(get: { session.error != nil }, set: { _ in session.error = nil })
        ) {
            Button("OK") { session.error = nil }
        } message: {
            Text(session.error ?? "")
        }
    }

    private var hasSelection: Bool {
        session.clipboard.hasSelection || session.start != nil || session.selection != nil || session.roadPin != nil
            || session.grid.origin != nil || session.brush.canClear
            || session.removal != nil || session.layout.preview != nil
    }

    private var toolbar: some View {
        let showPlayback = session.status != nil && !session.loading && !session.drawing
        return VStack(spacing: 0) {
            if showPlayback {
                PlaybackControls(session: session)
            }
            tools
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .buttonStyle(.plain)
        .compositingGroup()
        .shadow(color: ink.opacity(0.22), radius: 5, y: 2)
        .disabled(session.loading || session.clipboard.busy)
        // Redo rises slightly higher than the playback buttons.
        .padding(.top, showPlayback && session.canRedo && !session.playing ? 8 : 0)
    }

    // Keep the first two hit areas stationary. Only the space to their
    // right changes when a menu opens or a street is being drawn.
    private var tools: some View {
        HStack(spacing: 2) {
            if session.bar == .buses {
                BusBack(session: session)
            } else {
                Button {
                    session.cue(session.bar == .play ? .tool : .close)
                    if session.bar == .clipboard {
                        session.backClipboard()
                    } else if session.drawing {
                        if hasSelection { session.backRoad() } else { session.stopDrawing() }
                    } else {
                        session.toggleMenu()
                    }
                } label: {
                    Image(
                        systemName: session.bar == .play
                            ? "line.3.horizontal" : hasSelection ? "chevron.left" : "xmark"
                    ).control()
                }
                .accessibilityLabel(session.bar == .play ? "Menu" : hasSelection ? "Back" : "Close")
                HistoryButtons(session: session, playBar: !session.drawing)
            }
            Divider().frame(height: 22).padding(.horizontal, 3)
            HStack(spacing: session.bar == .menu ? 2 : 4) {
                switch session.bar {
                case .buses: BusControls(session: session)
                case .play: playActions
                case .menu: menuActions
                case .clipboard: ClipboardActions(session: session)
                case .street, .layout: streetActions
                case .removeRoad: removalActions
                case .junction:
                    HStack {
                        JunctionIcon().frame(width: 18, height: 18)
                        Text("Junctions").font(.caption.bold())
                    }
                    Spacer(minLength: 0)
                    doneButton
                case .building: buildingActions
                }
            }
            .frame(maxWidth: .infinity)
            .id(session.bar)
            .transition(.opacity.combined(with: .scale(scale: 0.96)))
        }
        .frame(maxWidth: 346)
        .padding(4)
        .background(paper, in: Capsule())
    }

    @ViewBuilder private var playActions: some View {
        if session.status != nil {
            LayerPicker(session: session, open: $layers)
            Button { session.buses(.open) } label: {
                Image(systemName: "bus.fill").control()
            }
            .disabled(session.map == nil).accessibilityLabel("Buses")
            Button { session.junctions() } label: {
                JunctionIcon().frame(width: 23, height: 23).control()
            }.accessibilityLabel("Junctions")
            buildingMenu
            Button {
                roads = true
            } label: {
                Text("Roads").padding(.horizontal, 7).control(true)
            }
        } else {
            Button("Towns") { menuSheet = .towns(.device) }.frame(minHeight: 44)
        }
    }

    private var menuActions: some View {
        Group {
            Button {
                menuSheet = .towns(.device)
            } label: {
                if session.sandbox {
                    Text("Exit").control(true)
                } else {
                    Image(systemName: "folder").control()
                }
            }
            .accessibilityLabel(session.sandbox ? "Exit sandbox" : "Towns")
            Spacer(minLength: 0)
            Button {
                overview = .town
            } label: {
                Image(systemName: "chart.bar.fill").control()
            }
            .disabled(session.status == nil).accessibilityLabel("Town overview")
            Spacer(minLength: 0)
            Button {
                session.camera = nil
                session.save()
            } label: {
                Image(systemName: "scope").control()
            }
            .disabled(session.map == nil).accessibilityLabel("Fit town")
            Spacer(minLength: 0)
            Button { menuSheet = .settings } label: {
                Image(systemName: "gearshape.fill").control()
            }.accessibilityLabel("Settings")
        }
    }

    private var roadLabel: String {
        if let choice = session.layoutChoice { return choice.name }
        if session.roadMode == .reshape || session.roadMode.standalone { return session.roadMode.rawValue }
        if session.roadMode == .parallel { return "Parallel · \(session.parallelSpacing) m" }
        if session.roadMode == .grid { return "Grid · \(session.blockSize) m" }
        let road = session.road
        guard road.divided else { return road.name }
        let name = road.name.replacingOccurrences(of: "Three-lane ", with: "").capitalized
        return session.paired ? "\(name) \(road.forward)+\(road.forward)" : "\(name) \(road.forward) ↑"
    }

    @ViewBuilder private var streetActions: some View {
        Button {
            roads = true
        } label: {
            HStack(spacing: 3) {
                VStack(spacing: 1) {
                    Text(roadLabel).font(.caption.bold()).lineLimit(2).minimumScaleFactor(0.8)
                    if session.roadMode == .upgrade { Text("Upgrade").font(.caption2) }
                }
                Image(systemName: "chevron.up").font(.caption2.bold())
            }.control()
        }
        .accessibilityLabel(roadLabel)
        .accessibilityValue(session.roadMode == .upgrade ? "Upgrade" : "")
        Spacer(minLength: 0)
        if session.bar == .street && session.roadMode == .draw {
            RoadOptionsButton(session: session)
        }
        if session.bar == .street && session.roadMode.confirms {
            Button(action: session.confirmRoad) {
                Text(session.roadMode.cutting ? "Cut" : "Build")
                    .padding(.horizontal, 12).control(session.pendingRoad != nil)
            }.disabled(session.pendingRoad == nil)
        } else if session.bar == .street && session.roadMode == .clearTraffic {
            Button(action: session.clearTraffic) {
                Text("Clear").padding(.horizontal, 12).control(session.brush.canClear)
                    .opacity(session.brush.canClear ? 1 : 0.4)
            }
            .disabled(!session.brush.canClear)
            .accessibilityLabel("Clear selected vehicles")
        } else if session.layoutRequest != nil {
            Button { session.buildLayout() } label: {
                Text("Build").padding(.horizontal, 14).control(session.layout.canBuild)
                    .opacity(session.layout.canBuild ? 1 : 0.4)
            }
            .disabled(!session.layout.canBuild)
        } else {
            doneButton
        }
    }

    private func buildingName(_ tool: BuildingTool) -> String {
        switch tool {
        case .place(let model):
            let item = session.choices[Int(model)]
            return item.shortName + (item.remaining.map { " ×\($0)" } ?? "")
        case .move: return "Move"
        case .remove: return "Remove"
        }
    }

    private var buildingMenu: some View {
        Button {
            catalogue = true
        } label: {
            if let tool = session.buildingTool {
                HStack(spacing: 4) {
                    Text(buildingName(tool)).font(.caption.bold()).lineLimit(2)
                    Image(systemName: "chevron.up").font(.caption2.bold())
                }.control()
            } else {
                Image(systemName: "house.fill").control()
            }
        }
        .accessibilityLabel(session.buildingTool.map(buildingName) ?? "Buildings")
    }

    @ViewBuilder private var removalActions: some View {
        Button { roads = true } label: {
            HStack(spacing: 4) {
                Text("Bulldoze")
                Image(systemName: "chevron.up")
            }
            .font(.caption.bold()).frame(minHeight: 44).contentShape(Rectangle())
        }
        Spacer(minLength: 0)
        if session.removal != nil {
            removeButton(action: session.removeSelectedRoad).accessibilityLabel("Confirm road removal")
        } else {
            doneButton
        }
    }

    @ViewBuilder private var buildingActions: some View {
        buildingMenu
        Spacer(minLength: 0)
        if session.buildingTool == .remove && session.selection != nil {
            removeButton(action: session.removeSelected).accessibilityLabel("Confirm removal")
        } else {
            doneButton
        }
    }

    private func removeButton(action: @escaping () -> Void) -> some View {
        Button(action: action) {
            Text("Remove").padding(.horizontal, 10).control().foregroundStyle(.white)
                .background(Color(red: 0.72, green: 0.16, blue: 0.14), in: Capsule())
        }
    }

    private var doneButton: some View {
        Button { session.cue(.close); session.stopDrawing() } label: {
            Text("Done").padding(.horizontal, 12).control(true)
        }
    }

    private func buildingHint(_ tool: BuildingTool) -> String {
        if let site = session.site { return site.note }
        if let notice = session.notice { return notice }
        switch tool {
        case .place(let model):
            let choice = session.choices[Int(model)]
            if choice.remaining == 0 { return "None left · Choose another building" }
            return choice.remaining == nil
                ? "Unlimited · Hold to preview · Lift to place" : "Hold to preview · Release beside a road"
        case .move:
            return session.selection == nil ? "Tap a building to move" : "Choose a new spot beside a road"
        case .remove:
            guard let selected = session.selection else { return "Tap a building to inspect it before removal" }
            let choice = session.choices[Int(selected.plot.model)]
            let consequence = choice.kind == 0 ? "Residents will leave town." : "Workers will lose their jobs."
            return "Remove \(choice.name.lowercased())? \(consequence)"
        }
    }

    private func quote(_ note: String, _ cost: Int32, _ allowed: Bool) -> some View {
        Text(allowed ? "\(note) · $\(cost)" : note)
            .foregroundStyle(allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
    }

    @ViewBuilder private var feedback: some View {
        if session.bar == .removeRoad {
            if let road = session.removal ?? session.removalPreview {
                Text(road.summary)
            } else {
                Text(session.notice ?? "Tap or slide to select a road")
            }
        } else if let choice = session.layoutRequest {
            if let draft = session.layout.preview {
                quote(draft.note, draft.cost, draft.allowed)
            } else {
                Text(choice.hint)
            }
        } else if session.bar == .junction {
            Text(session.map?.snapshot.junctions.isEmpty == true
                ? "Join three roads to make a junction"
                : session.notice ?? "Tap a ring to edit the junction")
        } else if let tool = session.buildingTool {
            Text(buildingHint(tool))
                .foregroundStyle(session.site?.allowed == false || session.notice != nil ? Color.red : ink)
        } else if session.roadMode != .draw {
            Text(session.roadHint)
                .foregroundStyle(session.roadRefused ? Color(red: 0.6, green: 0.12, blue: 0.1) : ink)
        } else if let draft = session.preview {
            quote(draft.summary, draft.cost, draft.allowed)
        } else if let notice = session.notice {
            Text(notice)
        } else {
            let hint = session.paired ? "Tap the centre of the divided highway" :
                session.options.flipped ? "Traffic runs back towards the start" :
                session.road.backward == 0 ? "Draw in the direction of traffic" :
                "Tap the start · Tap to extend · Drag to bend"
            let level = session.target?.level ?? session.options.level
            Text((level > 0 ? RoadOptions.name(level) + " · " : "") + (session.target?.note ?? hint))
        }
    }

    private func towns(_ page: TownPage) -> some View {
        TownLibrary(session: session, cloud: session.cloud, page: page) {
            afterLibrary = { importing = true }
            menuSheet = nil
        } export: { slot in
            afterLibrary = {
                exportName = slot.filename
                session.export(slot.id)
            }
            menuSheet = nil
        }
    }
}
