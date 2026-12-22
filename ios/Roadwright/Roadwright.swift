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
        case settings, help, towns(TownPage)
        var id: Self { self }
    }

    @State private var menuSheet: MenuSheet?
    @Environment(\.verticalSizeClass) private var height
    @Environment(\.horizontalSizeClass) private var width
    @Environment(\.dynamicTypeSize) private var typeSize
    @Environment(\.scenePhase) private var phase
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var importing = false
    @State private var exporting = false
    @State private var overview: OverviewPage?
    @State private var land = false
    @State private var landAfterAreas = false
    // A sheet makes way for a site on the map.
    @State private var showingSite = false
    @State private var layers = false
    @State private var catalogue = false
    @State private var roads = false
    @State private var roadGroup: UInt32 = 0
    @State private var layoutGroup: UInt32 = 0
    @State private var bothWays = true
    @State private var category: UInt32 = 0
    @State private var afterLibrary: (() -> Void)?
    @State private var levelUpChoice: LevelUpChoice?
    @State private var exportName = "Roadwright"

    private var sheetOpen: Bool {
        land || session.planningAreas || roads || catalogue || overview != nil || layers || menuSheet != nil
    }

    // The card of a site on the map, while nothing else is open. A phone on its
    // side has room for a banner or for this.
    private var visibleSite: LandSite? {
        guard session.bar == .play, !sheetOpen, session.inspector.request == nil,
              height != .compact || (session.visibleDay == nil && session.visibleCommutes == nil) else { return nil }
        return session.landSite
    }

    var body: some View {
        ZStack(alignment: .bottom) {
            #if ZOOM_BENCHMARK
            TownSurface(session: session).ignoresSafeArea()
            #else
            OrbitScreen(session: session, cloud: session.cloud)
                .onGeometryChange(for: CGSize.self) { $0.size } action: { session.mapSize = $0 }
            #endif
            VStack(spacing: 6) {
                if session.loading {
                    ProgressView().padding(8).background(paper, in: Circle())
                } else if !sheetOpen, let notice = session.visibleDay {
                    DailyBanner(session: session, notice: notice) { overview = .roads }.id(notice.id)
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
                    && (session.start == nil || session.options.continuing || session.preview != nil || session.notice != nil)
                {
                    // Larger words would cover the place under the finger.
                    feedback.font(.caption.bold()).multilineTextAlignment(.center)
                        .dynamicTypeSize(...(session.site == nil ? DynamicTypeSize.accessibility1 : .xxxLarge))
                        .padding(.horizontal, 12).padding(.vertical, 6)
                        .background(paper, in: RoundedRectangle(cornerRadius: 18))
                        .frame(maxWidth: session.site == nil ? 288 : 340).allowsHitTesting(false)
                }
                if let detail = session.inspector.detail {
                    InspectionSheet(session: session, detail: detail)
                } else if let heart = session.letters.reading {
                    ThanksCard(session: session, heart: heart)
                } else if let site = visibleSite {
                    LandSiteCard(session: session, site: site) { land = true }
                }
                toolbar
            }
            .padding(.bottom, 6)
            .animation(reduceMotion ? nil : .snappy(duration: 0.2), value: session.bar)
        }
        .overlay(alignment: .trailing) {
            if session.showsRoadHeights && !sheetOpen {
                RoadHeightBar(session: session).padding(.trailing, 10)
            }
        }
        .overlay(alignment: .top) {
            VStack(spacing: 0) {
                if let status = session.status, !session.loading {
                    HStack(spacing: 4) {
                        if let level = session.visibleLevel, let map = session.map {
                            LevelButton(session: session, level: level) { overview = .goals }
                                .id(ObjectIdentifier(map))
                        }
                        Spacer(minLength: 0)
                        TownBalance(status: status, sandbox: session.sandbox, editing: session.holdsClock)
                    }
                    // Let the taller label set the height of both capsules.
                    .fixedSize(horizontal: false, vertical: true)
                    .frame(maxWidth: 420)
                    .padding(.horizontal, 10).padding(.top, 6)
                    .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { session.barHeight = $0 }
                    .buttonStyle(.plain)
                    .compositingGroup()
                    .shadow(color: ink.opacity(0.20), radius: 4, y: 2)
                }
                if session.bar == .play, let level = session.visibleLevel, level <= 3, session.overlay == nil {
                    MapGuide(session: session)
                } else if session.bar == .street, let street = session.sketchedStreet {
                    SketchBar(session: session, street: street)
                }
                if let overlay = session.overlay, session.showsLayerKey {
                    LayerKey(session: session, overlay: overlay).id(overlay.layer)
                        // Leave room for the map that it explains.
                        .dynamicTypeSize(...DynamicTypeSize.accessibility1)
                }
            }
        }
        // The second tap of a double tap on that sheet must not reach Undo or
        // Roads under it. Wait for the sheet to close, and a double tap more.
        .allowsHitTesting(!showingSite)
        .task(id: session.landSite) {
            guard session.landSite != nil else { return }
            showingSite = true
            try? await Task.sleep(for: .milliseconds(700))
            showingSite = false
        }
        .accessibilityHidden(session.planningAreas)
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
            set: { if !$0 { session.closeBusSheet() } }
        )) {
            BusManager(session: session)
        }
        .modifier(LeaveSchedule(session: session, page: false))
        .fullScreenCover(isPresented: $session.planningAreas, onDismiss: {
            if landAfterAreas {
                landAfterAreas = false
                land = true
            }
        }) {
            AreaScreen(session: session) {
                landAfterAreas = true
                session.planningAreas = false
            }
        }
        .sheet(isPresented: $land) {
            LandExpansion(session: session, missions: session.choices.first?.remaining != nil)
        }
        .sheet(item: $overview) { page in
            TownOverview(session: session, page: page)
        }
        .sheet(item: Binding(
            get: { sheetOpen ? nil : session.visibleReward },
            set: { if $0 == nil { session.reward = nil } }
        ), onDismiss: {
            if let choice = levelUpChoice { open(choice) }
            levelUpChoice = nil
        }) { window in
            LevelUpSheet(window: window) { choice in
                levelUpChoice = choice
                session.reward = nil
            }
        }
        .onChange(of: sheetOpen) { _, open in
            if open { session.cue(.tool) }
        }
        .sheet(isPresented: $roads) {
            RoadCatalogue(session: session, category: $roadGroup, layoutGroup: $layoutGroup, bothWays: $bothWays)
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
            case .help: HelpSheet(session: session)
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

    private func open(_ choice: LevelUpChoice) {
        switch choice {
        case .expand: land = true
        case .secondTown:
            if session.bar == .play { session.toggleMenu() }
            session.planningAreas = true
        case .goals: overview = .goals
        case .place(let model): session.buildings(.place(model))
        case .tool(let tool): session.use(tool)
        }
    }

    private var hasSelection: Bool {
        session.clipboard.hasSelection || session.start != nil || session.selection != nil || session.roadPin != nil
            || session.grid.origin != nil || session.brush.canClear || session.pendingRoad != nil
            || session.removal != nil || session.layout.preview != nil || session.ramp.site != nil
    }

    private var wide: Bool {
        (height == .compact || width == .regular) && typeSize <= .large
    }

    private var toolbar: some View {
        VStack(spacing: 6) {
            if session.bar == .menu {
                PlayMenu(session: session) {
                    overview = .town
                } saves: {
                    menuSheet = .towns(.device)
                } settings: {
                    menuSheet = .settings
                } help: {
                    menuSheet = .help
                }
            }
            if session.bar == .play || session.bar == .menu {
                navigation
            } else {
                if !session.drawing {
                    PlaybackControls(session: session).background(paper, in: Capsule())
                }
                tools
            }
        }
        .frame(maxWidth: wide && session.bar == .play ? 680 : 440)
        .padding(.horizontal, 8)
        .buttonStyle(.plain)
        .compositingGroup()
        .shadow(color: ink.opacity(0.22), radius: 5, y: 2)
        .disabled(session.loading || session.clipboard.busy)
    }

    private var navigation: some View {
        let open = session.bar == .menu
        let layout = wide ? AnyLayout(HStackLayout(spacing: 6)) : AnyLayout(VStackLayout(spacing: 4))
        return layout {
            if !open, session.status != nil {
                HStack(spacing: 4) {
                    Button { roads = true } label: {
                        ToolLabel(title: "Roads", icon: "road.lanes")
                    }
                    Button { catalogue = true } label: {
                        ToolLabel(title: "Buildings", icon: "house.fill")
                    }
                    Button { session.junctions() } label: {
                        ToolLabel(title: "Junctions", icon: "arrow.triangle.branch")
                            .accessibilityLabel("Edit junctions")
                    }
                    Button { session.buses(.open) } label: {
                        ToolLabel(title: "Transport", icon: "bus.fill")
                    }
                    .disabled(session.map == nil)
                }
                if wide { Divider().frame(height: 32) } else { Divider() }
            }
            HStack(spacing: 0) {
                Button {
                    session.cue(open ? .close : .tool)
                    session.toggleMenu()
                } label: {
                    ToolLabel(title: open ? "Close" : "Menu",
                              icon: open ? "xmark" : "line.3.horizontal", selected: open)
                }
                if session.status != nil {
                    HistoryButtons(session: session)
                    PlaybackControls(session: session)
                        .padding(.horizontal, 4)
                    LayerPicker(session: session, open: $layers)
                } else {
                    Button("Saved games") { menuSheet = .towns(.device) }.frame(minHeight: 44)
                }
            }
            .frame(minWidth: wide ? 300 : nil)
        }
        .padding(6)
        .background(paper, in: RoundedRectangle(cornerRadius: 24))
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
    }

    private var tools: some View {
        // Keep the same rows when an edit enables Redo or changes the selection.
        let layout = wide ? AnyLayout(HStackLayout(spacing: 4)) : AnyLayout(VStackLayout(spacing: 2))
        return layout {
            toolNavigation
            if wide { Divider().frame(height: 22) }
            toolActions
        }
        .lineLimit(1).minimumScaleFactor(0.75)
        .dynamicTypeSize(...DynamicTypeSize.xxxLarge)
        .padding(6)
        .background(paper, in: RoundedRectangle(cornerRadius: 24))
    }

    private var toolNavigation: some View {
        HStack(spacing: 2) {
            if session.bar == .buses {
                BusBack(session: session)
            } else {
                Button {
                    session.cue(.close)
                    if session.bar == .clipboard {
                        session.backClipboard()
                    } else if hasSelection {
                        session.backRoad()
                    } else {
                        session.stopDrawing()
                    }
                } label: {
                    Group {
                        if session.start != nil && session.options.continuing {
                            Text("New\nstreet").font(.caption.bold()).lineLimit(2)
                                .multilineTextAlignment(.center)
                                .accessibilityLabel("Start a new street")
                        } else if session.bar == .removeRoad && hasSelection {
                            ToolLabel(title: "Cancel", icon: "xmark")
                        } else {
                            ToolLabel(title: hasSelection ? "Back" : "Close",
                                      icon: hasSelection ? "chevron.left" : "xmark")
                        }
                    }
                    .frame(width: 52, height: 48).contentShape(Rectangle())
                }
                HistoryButtons(session: session, labelled: true)
            }
        }
    }

    private var toolActions: some View {
        HStack(spacing: 4) {
            switch session.bar {
            case .buses: BusControls(session: session)
            case .play, .menu: EmptyView()
            case .clipboard: ClipboardActions(session: session)
            case .street, .layout: streetActions
            case .removeRoad: removalActions
            case .junction:
                Button {
                    roadGroup = 4
                    roads = true
                } label: {
                    ToolLabel(title: "New layouts", icon: "arrow.triangle.2.circlepath")
                }
                Spacer(minLength: 0)
                doneButton
            case .building: buildingActions
            }
        }
        .frame(maxWidth: .infinity)
        .id(session.bar)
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
        if session.bar == .street && session.roadMode.ramp {
            Button(action: session.buildRamp) {
                Text("Build").padding(.horizontal, 12).control(session.ramp.canBuild)
            }.disabled(!session.ramp.canBuild)
        } else if session.bar == .street && (session.roadMode.confirms || session.pendingRoad != nil) {
            Button(action: session.confirmRoad) {
                Text(session.roadMode.confirmation)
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
            if session.layoutChoice?.interchange == true {
                InterchangeRotation(session: session)
            }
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
            HStack(spacing: 4) {
                Text(session.buildingTool.map(buildingName) ?? "Buildings").font(.caption.bold()).lineLimit(2)
                Image(systemName: "chevron.up").font(.caption2.bold())
            }.control()
        }
        .accessibilityLabel(session.buildingTool.map(buildingName) ?? "Buildings")
    }

    @ViewBuilder private var removalActions: some View {
        if session.selection == nil && session.removal == nil {
            Button { roads = true } label: {
                HStack(spacing: 4) {
                    Text("Bulldoze")
                    Image(systemName: "chevron.up")
                }
                .font(.caption.bold()).frame(minHeight: 44).contentShape(Rectangle())
            }
        }
        Spacer(minLength: 0)
        if session.selection != nil {
            removeButton(action: session.removeSelected).accessibilityLabel("Confirm building removal")
        } else if session.removal != nil {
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
        if let row = session.row { return row.words }
        if let built = session.rowBuilt { return built }
        if let notice = session.notice { return notice }
        switch tool {
        case .place(let model):
            let choice = session.choices[Int(model)]
            if choice.remaining == 0 { return "None left · Choose another building" }
            return choice.remaining == nil
                ? "Unlimited · Hold to aim one · Slide along a road for a row" : "Hold to aim one · Slide along a road for a row"
        case .move:
            return session.selection == nil ? "Tap a building to move" : "Choose a new spot beside a road"
        case .remove:
            guard let selected = session.selection else { return "Tap a building to inspect it before removal" }
            return removalHint(selected)
        }
    }

    private func removalHint(_ selected: BuildingTarget) -> String {
        let choice = session.choices[Int(selected.plot.model)]
        let consequence = choice.kind == 0 ? "Residents will leave town." : "Workers will lose their jobs."
        return "Remove \(choice.name.lowercased())? Free. \(consequence)"
    }

    private func quote(_ note: String, _ cost: Int32, _ upkeep: Int32, _ allowed: Bool) -> some View {
        planned(allowed ? "\(note) · \(dollars(Int(cost), signed: false))" + upkeepNote(upkeep) : note, allowed)
    }

    private func planned(_ words: String, _ allowed: Bool) -> some View {
        Text(words).foregroundStyle(allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
    }

    @ViewBuilder private var feedback: some View {
        if session.bar == .removeRoad {
            if let plot = session.selection ?? session.plotPreview {
                Text(removalHint(plot))
            } else if let road = session.removal ?? session.removalPreview {
                Text(road.summary)
            } else {
                Text(session.notice ?? "Tap or slide to select a building or road")
            }
        } else if let choice = session.layoutRequest {
            if let draft = session.layout.preview {
                if session.layoutChoice?.interchange == true {
                    HStack(spacing: 6) {
                        InterchangeOverview(draft: draft)
                        quote(session.interchangeHint(draft), draft.cost, draft.upkeep, draft.allowed)
                    }
                } else {
                    planned(draft.finished?.words ?? draft.note, draft.allowed)
                }
            } else {
                Text(choice.hint)
            }
        } else if session.bar == .junction {
            Text(session.map?.snapshot.junctions.isEmpty == true
                ? "Join three roads to make a junction"
                : session.notice ?? "Tap a ring to edit the junction")
        } else if let tool = session.buildingTool {
            if let site = session.site {
                PlacingLabels(site: site).foregroundStyle(site.allowed ? ink : Color(red: 0.6, green: 0.12, blue: 0.1))
                    .onGeometryChange(for: CGFloat.self) { $0.size.height } action: { session.placingHeight = $0 }
            } else {
                Text(buildingHint(tool)).foregroundStyle(session.notice == nil ? ink : Color.red)
            }
        } else if session.roadMode != .draw {
            Text(session.roadHint)
                .foregroundStyle(session.roadRefused ? Color(red: 0.6, green: 0.12, blue: 0.1) : ink)
        } else if let draft = session.preview {
            planned(draft.summary, draft.allowed)
        } else if let notice = session.notice {
            Text(notice)
        } else {
            let level = session.target?.level ?? session.options.level
            Text((level > 0 ? RoadOptions.name(level) + " · " : "") + session.streetHint)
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
