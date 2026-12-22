import SwiftUI
import UniformTypeIdentifiers

struct TownDocument: FileDocument {
    static var readableContentTypes: [UTType] { [.json] }
    let data: Data
    init(data: Data) { self.data = data }
    init(configuration: ReadConfiguration) throws {
        guard let data = configuration.file.regularFileContents else { throw TownError.damaged }
        self.data = data
    }
    func fileWrapper(configuration: WriteConfiguration) throws -> FileWrapper {
        FileWrapper(regularFileWithContents: data)
    }
}

enum Source {
    case resume
    case slot(UUID)
    case file(URL)
    case restore(Data)
    case example
    case new(StartMap, name: String)
    case unlimited
    case allTools(name: String, freeBuild: Bool)
    case sandbox, exitSandbox
}

// One worker owns the game and all disk access. No timer runs while a
// street is being drawn, so a release can use the same plan as its preview.
private actor Worker {
    let store: TownStore
    init(store: TownStore) { self.store = store }
    var town: Town?
    private var original: Town?

    func load(_ source: Source, owner: UUID? = nil) throws -> (MapPaths, Status, Camera?) {
        let next: Town
        switch source {
        case .sandbox:
            guard let town, original == nil else { throw TownError.changed }
            next = try Town(start: town.startMap, name: "Sandbox", sandbox: true)
            next.game.unlockTools()
            next.game.setFreeBuild(on: true)
            original = town
        case .exitSandbox:
            guard let original else { throw TownError.changed }
            next = original
            self.original = nil
        case .resume:
            if let saved = try store.resume() { next = saved } else { return try load(.example) }
        case .allTools(let name, let freeBuild):
            guard let town else { throw TownError.damaged }
            next = try store.practice(town, name: name, freeBuild: freeBuild)
        case .unlimited:
            guard let town else { throw TownError.damaged }
            var copy = try Town(id: UUID(), data: town.export())
            copy.name = "Unlimited buildings"
            copy.game.allowAllBuildings()
            next = try store.add(copy.export())
        case .new(let start, let name):
            next = try store.create(start, name: name, owner: owner)
        case .example:
            guard let url = Bundle.main.url(forResource: "River", withExtension: "json") else {
                throw TownError.damaged
            }
            next = try store.add(Data(contentsOf: url))
        case .slot(let id): next = try store.open(id)
        case .restore(let data): next = try store.add(data)
        case .file(let url):
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let handle = try FileHandle(forReadingFrom: url)
            defer { try? handle.close() }
            guard let data = try handle.read(upToCount: TownStore.limit + 1) else {
                throw TownError.damaged
            }
            next = try store.add(data, owner: owner)
        }
        #if !ZOOM_BENCHMARK
        next.game.enableOrbit()
        #endif
        next.game.enableRaisedTraffic()
        town = next
        return (MapPaths(next.game), next.game.advance(steps: 0), next.camera)
    }

    func saveCopy(_ name: String, camera: Camera?, owner: UUID?) throws -> [Slot] {
        guard var current = town, original == nil else { throw TownError.changed }
        current.camera = camera
        try store.saveCopy(current, name: name, owner: owner)
        return try slots()
    }

    func deleteLocal(_ slot: Slot) throws -> [Slot] {
        guard slot.id != town?.id, original == nil else { throw TownError.changed }
        try store.deleteLocal(slot)
        return try slots()
    }

    func setFreeBuild(_ on: Bool) throws -> (MapPaths, Status) {
        guard let town, original == nil else { throw TownError.changed }
        town.game.setFreeBuild(on: on)
        return try snapshot()
    }

    func rename(_ name: String) throws -> [Slot] {
        guard let town else { throw TownError.damaged }
        self.town = try store.rename(town, to: name)
        return try store.slots()
    }

    func slots() throws -> [Slot] { try store.slots() }
    func raw(_ id: UUID) throws -> Data { try store.raw(id) }

    func setBackup(_ id: UUID, owner: UUID, enabled: Bool) throws -> [Slot] {
        try store.setBackup(id, owner: owner, enabled: enabled)
        return try slots()
    }

    func confirm(_ slot: Slot) throws -> [Slot] {
        try store.confirm(slot)
        return try slots()
    }

    func upload(_ slot: Slot, owner: UUID) throws -> TownUpload? {
        try store.upload(slot, owner: owner)
    }

    func save(_ camera: Camera?) throws {
        guard var current = town, original == nil else { return }
        current.camera = camera
        try store.save(current)
        town = current
    }

    func select(_ road: RoadChoice, paired: Bool) throws {
        guard town?.game.selectRoad(index: road.index, paired: paired) == true else { throw EditError() }
    }

    func target(_ point: CGPoint, reach: Float, options: StreetOptions) -> StreetTarget? {
        town?.game.aimStreet(x: Float(point.x), y: Float(point.y), reach: reach, options: options)
    }

    func preview(_ a: CGPoint, _ b: CGPoint, reach: Float, shape: StreetShape, options: RoadOptions) -> StreetPreview? {
        let start = StreetStart(x: Float(a.x), y: Float(a.y), level: options.startLevel)
        return town?.game.planStreet(start: start, x: Float(b.x), y: Float(b.y), reach: reach,
                                     shape: shape, options: options.settings)
    }

    func previewRamp(_ site: RampSite, end: CGPoint, reach: Float, entering: Bool) -> (StreetPreview?, String?) {
        guard let game = town?.game else { return (nil, nil) }
        guard let level = game.rampTargetLevel(x: Float(end.x), y: Float(end.y), reach: reach) else {
            game.cancelStreet()
            return (nil, "Two levels here · Aim farther along the road")
        }
        let settings = RoadOptions(startLevel: site.level, level: level, flipped: entering)
        let draft = preview(site.point, end, reach: reach, shape: .follow, options: settings)
        return (draft, site.problem(at: end, entering: entering, draft: draft))
    }

    func previewClipboard(_ target: ClipboardTarget) -> ClipboardPreview? {
        town?.game.previewClipboard(target: target)
    }

    func commitClipboard(_ action: ClipboardAction, id: UInt64) throws {
        guard let game = town?.game, action.apply(to: game, id: id) else { throw EditError() }
    }

    func previewLayout(_ request: LayoutRequest, site: LayoutSite) -> LayoutPreview? {
        town.flatMap { request.preview(in: $0.game, site: site) }
    }

    func buildLayout(_ id: UInt64) throws {
        guard town?.game.buildLayout(id: id) == true else { throw EditError() }
    }

    func trafficBrushLevels(_ path: [Float]) -> [Float] {
        town?.game.trafficBrushLevels(path: path) ?? []
    }

    func trafficBrush(_ path: [Float], commit: Bool) -> [Float] {
        town?.game.trafficBrush(path: path, commit: commit) ?? []
    }

    func changeRoad(_ edit: RoadEdit, reach: Float, commit: Bool) -> RoadPlan? {
        town?.game.changeRoad(edit: edit, reach: reach, commit: commit)
    }

    func lights(_ node: UInt32, opening: Bool) -> LightsNow? {
        opening ? town?.game.openLights(node: node) : town?.game.lightsNow(node: node)
    }

    func junction(_ node: UInt32) -> JunctionView? { town?.game.junction(node: node) }

    func apply(_ edit: JunctionEdit, to panel: JunctionView) -> Bool {
        town?.game.changeJunction(node: panel.node, revision: panel.revision, change: edit) == true
    }

    func cancel() { town?.game.cancelStreet() }

    func catalogue() -> [BuildingChoice] { town?.game.buildingCatalogue() ?? [] }

    func buses(_ request: Transit.Request, _ current: Transit) throws -> (Transit, Status?) {
        guard let game = town?.game else { throw EditError() }
        var state = current
        let changed = try state.apply(request, game: game)
        return (state, changed ? game.advance(steps: 0) : nil)
    }

    func route(of line: UInt32) throws -> BusLineRoute? { try town.map { try BusLineRoute(line, $0.game) } }

    func accounts() throws -> Accounts {
        guard let town else { throw TownError.damaged }
        return try Accounts(game: town.game)
    }

    // An unchanged answer keeps its detail, so nothing reads its report again.
    func inspect(_ request: InspectionRequest, current: InspectionDetail? = nil) -> InspectionDetail? {
        town?.game.inspect(request: request).map { frame in
            if let current, current.frame == frame { return current }
            return InspectionDetail(frame)
        }
    }

    func busReach(at point: CGPoint) -> BusReach? { town?.game.busReach(x: Float(point.x), y: Float(point.y)) }

    func statistics() -> [TownReading] { town?.game.statistics() ?? [] }

    func overlay(_ layer: MapLayer, on map: MapPaths, size: CGFloat, filter: Int? = nil,
                 previous: TrafficOverlay? = nil) -> TrafficOverlay? {
        guard let game = town?.game else { return nil }
        return TrafficOverlay(game: game, layer: layer, map: map, previous: previous, filter: filter, size: size)
    }

    func commutes() -> (sample: CommuteSample?, edits: UInt32) {
        guard let game = town?.game else { return (nil, 0) }
        return (game.generatedPlay() ? game.roadReport()?.repair?.sample : game.commuteSample(), game.roadEdits())
    }

    func roadReport() -> RoadReport? { town?.game.roadReport() }

    func suggestStreet() -> SuggestedStreet? { town?.game.suggestStreet() }

    func nextUnlocks() -> [NewUnlock] { town?.game.nextUnlocks() ?? [] }

    func queueAdvice() -> QueueAdvice? { town?.game.queueAdvice() }

    func numberedTown() -> Bool { town?.game.generatedPlay() ?? true }

    func streetVoice(_ view: CGRect) -> StreetVoice? {
        town?.game.streetVoice(left: Float(view.minX), top: Float(view.minY),
                               right: Float(view.maxX), bottom: Float(view.maxY))
    }

    func progress() -> TownProgress? { town?.game.progression() }

    func townGlance() -> TownGlance? { town?.game.townGlance() }

    // Read the window before the clock runs on: it shows the level just reached.
    func takeReward() -> LevelUpWindow? {
        guard let game = town?.game, let reward = game.takeReward() else { return nil }
        return game.levelUpWindow(reward: reward)
    }

    func pick(_ point: CGPoint) -> BuildingTarget? {
        town?.game.buildingTarget(x: Float(point.x), y: Float(point.y))
    }

    func site(_ point: CGPoint, model: UInt32, source: BuildingTarget?, commit: Bool) -> BuildingSite? {
        town?.game.buildingSite(
            x: Float(point.x), y: Float(point.y), model: model, source: source, commit: commit)
    }

    // Tries every place the finger passed. The map comes back when one went up.
    func extendRow(_ path: [CGPoint], model: UInt32) throws -> (BuildingRow?, (MapPaths, Status)?) {
        guard let game = town?.game else { throw EditError() }
        let rows = path.compactMap { game.placeInRow(x: Float($0.x), y: Float($0.y), model: model) }
        return (rows.last, rows.contains(where: \.built) ? try snapshot() : nil)
    }

    func endRow() -> String? { town?.game.endBuildingRow() }

    func remove(_ source: BuildingTarget) throws {
        guard town?.game.removeBuilding(source: source) == true else { throw EditError() }
    }

    func roadRemoval(_ stroke: Stroke) -> RoadRemoval? {
        if let road = stroke.orbitRoad { return town?.game.roadRemovalById(road: road) }
        return town?.game.roadRemoval(x: Float(stroke.point.x), y: Float(stroke.point.y), reach: stroke.reach)
    }

    func remove(_ source: RoadRemoval) throws {
        guard town?.game.removeRoad(road: source.road, revision: source.revision) == true else { throw EditError() }
    }

    func unlockTile(x: Int32, y: Int32, revision: UInt32) throws -> MapPaths {
        guard let game = town?.game, game.unlockTile(x: x, y: y, revision: revision) else { throw EditError() }
        return MapPaths(game)
    }

    func snapshot() throws -> (MapPaths, Status) {
        guard let game = town?.game else { throw EditError() }
        return (MapPaths(game), game.advance(steps: 0))
    }

    func buildStreet(_ id: UInt64) throws -> (MapPaths, Status) {
        guard town?.game.buildStreet(id: id) == true else { throw EditError() }
        return try snapshot()
    }

    func replay(redo: Bool) throws -> (MapPaths, Status) {
        guard let game = town?.game else { throw EditError() }
        let changed = redo ? game.redo() : game.undo()
        guard changed else { throw EditError(reason: game.refusal()) }
        return try snapshot()
    }

    func study<T: Sendable>(_ read: @Sendable (Game) -> T) -> T? { town.map { read($0.game) } }

    func tick(_ buildings: UInt32, level: UInt32, steps: UInt16) -> (Status, MapPaths?)? {
        guard let game = town?.game else { return nil }
        let status = game.advance(steps: steps)
        return (status, status.buildings == buildings && status.level == level ? nil : MapPaths(game))
    }
}

private struct EditError: LocalizedError {
    var reason = ""
    var errorDescription: String? { reason.isEmpty ? "The town changed. Try the edit again." : reason }
}

@MainActor
final class Session: ObservableObject {
    var cue: (GameCue) -> Void = { _ in }
    private var snapped = false

    private func highlightSnap(_ connected: Bool) {
        if connected && !snapped { cue(.tick) }
        snapped = connected
    }

    @Published var junction = JunctionSelection() {
        didSet { if (oldValue.panel == nil) != (junction.panel == nil) { updatePlayback() } }
    }
    @Published var slots: [Slot] = []
    @Published var map: MapPaths?
    @Published var status: Status?
    @Published private(set) var overlay: TrafficOverlay?
    @Published var legendHeight: CGFloat = 0
    // The level and the money over the map. They grow with the text.
    @Published var barHeight: CGFloat = 54
    // A route takes shape over the layer that it should serve.
    var showsLayerKey: Bool { overlay != nil && (!drawing || bar == .buses) }
    @Published var reward: LevelUpWindow? {
        didSet {
            if reward != nil { daily = nil }
            updatePlayback()
        }
    }
    @Published var commutes = CommuteFeedback.waiting
    // The road edits up to the last sample. Rust counts them.
    private var roadEdits: UInt32 = 0
    // Both, as the player left them for the sandbox. The same town comes back.
    private var aside: (commutes: CommuteFeedback, roadEdits: UInt32)?
    @Published var daily: DailyNotice?
    @Published var goalHelp = GoalHelp()
    @Published var camera: Camera? {
        didSet { if drawing { saved = false } }
    }
    nonisolated static let layouts = layoutCatalogue()
    @Published private(set) var layout = LayoutTool()
    var interchangeDegrees = 0
    @Published var clipboard = ClipboardTool()
    nonisolated static let roads = roadCatalogue()
    @Published private(set) var road = Session.roads[0]
    @Published private(set) var paired = false
    @Published private(set) var roadMode = RoadMode.draw
    @Published private(set) var ramp = RampTool()
    @Published private(set) var roadPin: RoadPin?
    @Published private(set) var roadPlan: RoadPlan?
    @Published private(set) var pendingRoad: (RoadEdit, Float)?
    @Published private(set) var grid = RoadGrid()
    @Published private(set) var parallelSpacing = 60
    @Published private(set) var blockSize = 64
    @Published private(set) var brush = TrafficBrush()
    @Published var options = RoadOptions()
    @Published var target: StreetTarget?
    @Published var corner: CGPoint?
    @Published var notice: String?
    @Published private(set) var choices: [BuildingChoice] = []
    @Published private(set) var selection: BuildingTarget?
    @Published private(set) var site: BuildingSite?
    // Buildings going up under a finger that slides along a road.
    @Published private(set) var row: RowDraft?
    // What the last row put up, until the next touch.
    @Published private(set) var rowBuilt: String?
    // How much of the screen the words about a new building take.
    var placingHeight: CGFloat = 0
    @Published private(set) var plotPreview: BuildingTarget?
    private var inspectedRemoval: (id: String, expanded: Bool, people: Bool)?
    @Published private(set) var removalPreview: RoadRemoval?
    @Published private(set) var removal: RoadRemoval?
    private var pins = RoadPins()
    private var playback = Playback()
    var speed: Playback.Speed { playback.speed }
    private(set) var trafficDeadline: ContinuousClock.Instant?
    var sceneActive = true

    // Keep the player's choice while a tool needs a still map. Leaving
    // the app or pausing during an edit cancels the automatic restart.
    private var wantsPlay = false
    var playing: Bool {
        get { clockRunning }
        set {
            wantsPlay = newValue
            updatePlayback()
        }
    }

    // Which town plays now. A sound that waited checks that it is the same one.
    private var opened = 0
    var playingTown: Int? { playing ? opened : nil }

    @Published var planningAreas = false {
        didSet { updatePlayback() }
    }

    @Published private var clockRunning = false

    private func updatePlayback() {
        // The level up window holds the clock, as in the web game.
        let run = wantsPlay && !holdsClock && !planningAreas && visibleReward == nil
        guard clockRunning != run else { return }
        clockRunning = run
        if run {
            playback = Playback(speed: speed)
        } else {
            trafficDeadline = nil
            if !loading && overlay != nil {
                enqueue { [self] in
                    guard !playing, let current = overlay, let map else { return }
                    overlay = await worker.overlay(current.layer, on: map, size: current.surveySize(at: overlayZoom),
                        filter: current.filter, previous: current)
                }
            }
        }
    }

    enum Bar: Hashable {
        case play, menu, street, junction, removeRoad, buses, clipboard
        case layout(UInt32)
        case building(BuildingTool)
    }
    @Published var letters = Letters()
    @Published var inspector = Inspector()
    @Published var land = LandScouting()
    @Published private(set) var bar = Bar.play {
        didSet {
            updatePlayback()
            if oldValue == .clipboard && bar != .clipboard { clipboard.reset(pasting: false) }
            if bar != .play { dismissInspection() }
            if drawing && !loading { cue(.choose) }
        }
    }
    // Goes up with each change of the buses. The map draws them again.
    private(set) var transitChanges = 0
    @Published var transit = Transit() {
        didSet {
            transitChanges += 1
            if oldValue.editing != transit.editing { updatePlayback() }
        }
    }
    // A tool holds the clock. The town runs on behind the panel of a junction,
    // so its lights can be watched and measured.
    var holdsClock: Bool { drawing && junction.panel == nil }
    var drawing: Bool { bar == .buses ? transit.editing : bar != .play && bar != .menu }
    var layoutChoice: LayoutChoice? {
        if case .layout(let index) = bar { return Session.layouts[Int(index)] }
        return nil
    }
    var buildingTool: BuildingTool? {
        if case .building(let tool) = bar { return tool }
        return nil
    }
    var canUndo: Bool { status?.canUndo == true && !loading }
    var canRedo: Bool { status?.canRedo == true && !loading }
    @Published var start: CGPoint?
    @Published var preview: StreetPreview?
    @Published var error: String?
    @Published var document: TownDocument?
    @Published var loading = false
    @Published var saved = true
    @Published private(set) var sandbox = false
    let cloud: CloudSaves
    private let worker: Worker
    private var last: Task<Void, Never>?
    private var cameraAtSave: Camera?
    private(set) var cameraSave: Task<Void, Never>?
    private var generation = 0
    private(set) var gesture = 0

    init(
        store: TownStore = TownStore(
            directory: URL.applicationSupportDirectory.appendingPathComponent("Towns")),
        cloud: CloudSaves? = nil
    ) {
        worker = Worker(store: store)
        self.cloud = cloud ?? CloudSaves()
    }

    func waitForInput() async { await last?.value }

    // Read a sheet once when paused, or once a second during play.
    func refreshReport(_ read: () async -> Void) async {
        while !Task.isCancelled {
            await read()
            guard playing else { return }
            try? await Task.sleep(for: .seconds(1))
        }
    }

    func accounts() async throws -> Accounts {
        await waitForInput()
        return try await worker.accounts()
    }

    func queueAdvice() async -> QueueAdvice? { await worker.queueAdvice() }

    // Let the map read what it shows. This does not wait for queued edits.
    let mapStudy = MapStudy()
    func study<T: Sendable>(_ read: @escaping @Sendable (Game) -> T) async -> T? { await worker.study(read) }

    func roadReport() async -> RoadReport? { await worker.roadReport() }

    func suggestStreet() async -> SuggestedStreet? { await worker.suggestStreet() }

    func nextUnlocks() async -> [NewUnlock] { await worker.nextUnlocks() }

    // Towns from a numbered map have shops, shifts and tiles.
    func numberedTown() async -> Bool { await worker.numberedTown() }

    func streetVoice(_ view: CGRect) async -> StreetVoice? { await worker.streetVoice(view) }

    var store: TownStore { worker.store }

    func reviewQueue(_ report: QueueAdvice, on survey: MapPaths, lanes: Bool) async -> Bool {
        let panel = lanes ? await worker.junction(report.node) : nil
        guard !lanes || panel != nil else { return false }
        return showQueue(panel, x: report.x, y: report.y, on: survey)
    }

    // The junction can be gone by now. Ask for the queue again, then open its
    // lanes, or the place where it was.
    func review(_ queue: QueuePeak, on survey: MapPaths) async -> Bool {
        let latest = await roadReport()?.queues.first { $0.kind == queue.kind }
        guard !Task.isCancelled, let latest else { return false }
        let panel = if let node = latest.node { await worker.junction(node) } else { JunctionView?.none }
        return showQueue(panel, x: latest.x, y: latest.y, on: survey)
    }

    private func showQueue(_ panel: JunctionView?, x: Float, y: Float, on survey: MapPaths) -> Bool {
        guard !Task.isCancelled, guide(.locate(x: x, y: y), on: survey) else { return false }
        if let panel {
            junctions()
            junction = JunctionSelection(panel: panel, lanesFirst: true)
        } else {
            showLayer(.flow)
        }
        return true
    }

    func townProgress() async -> TownProgress? {
        await waitForInput()
        return await worker.progress()
    }

    func townGlance() async -> TownGlance? {
        await waitForInput()
        return await worker.townGlance()
    }

    // Keep gestures, background saves and file changes in submission order.
    private func enqueue(_ action: @escaping @MainActor () async throws -> Void) {
        let previous = last
        last = Task {
            await previous?.value
            do { try await action() } catch {
                playing = false
                cue(.refused)
                self.error = error.localizedDescription
            }
        }
    }

    func statistics() async -> [TownReading] {
        await waitForInput()
        return await worker.statistics()
    }

    private var overlayZoom: CGFloat = 1
    private(set) var overlayBasis = CGAffineTransform.identity
    private var overlayLift = CGVector.zero
    func updateOverlayZoom(_ zoom: CGFloat, basis: CGAffineTransform = .identity, lift: CGVector = .zero) {
        overlayBasis = basis
        overlayLift = lift
        let changed = DemandSurvey.districtSize(overlayZoom) != DemandSurvey.districtSize(zoom)
        overlayZoom = zoom
        guard changed, overlay?.survey != nil else { return }
        enqueue { [self] in
            guard let current = overlay, let survey = current.survey, let map else { return }
            let size = current.surveySize(at: overlayZoom)
            guard size != survey.size else { return }
            overlay = await worker.overlay(current.layer, on: map, size: size, filter: current.filter, previous: current)
        }
    }

    func filterLayer(_ band: Int?) {
        enqueue { [self] in
            guard let current = overlay, let map, band.map(current.counts.indices.contains) ?? true else { return }
            overlay = await worker.overlay(current.layer, on: map, size: DemandSurvey.districtSize(overlayZoom),
                filter: current.filter == band ? nil : band, previous: current)
        }
    }

    func findNext(in viewport: CGSize) {
        enqueue { [self] in
            guard let focus = overlay?.findNext(in: viewport, zoom: overlayZoom,
                                                basis: overlayBasis, lift: overlayLift) else { return }
            stopFollowing()
            camera = focus
        }
    }

    // The size of the whole map on screen, behind the bars and sheets.
    var mapSize = CGSize.zero {
        didSet { if mapSize != oldValue { showSite(beside: land.card) } }
    }

    // Show all of an area, clear of the clock and the toolbar.
    func frame(_ area: CGRect) {
        guard !area.isNull else { return }
        stopFollowing()
        let room = CGSize(width: max(60, mapSize.width), height: max(60, mapSize.height - 260))
        camera = TrafficOverlay.fit(area, in: room, basis: overlayBasis)
    }

    func showLayer(_ layer: MapLayer?) {
        enqueue { [self] in
            cue(.choose)
            guard let layer, let map else { overlay = nil; return }
            overlay = await worker.overlay(layer, on: map, size: DemandSurvey.districtSize(overlayZoom))
        }
    }

    // Never reuse a survey across an edit or a change of town.
    private func display(_ update: (MapPaths?, Status)) async {
        let (changed, frame) = update
        if let current = overlay, let paths = changed ?? map,
            changed != nil || !playing || frame.tick == status?.tick
                || current.layer.needsRefresh(from: status?.tick ?? 0, to: frame.tick)
        {
            let previous = changed == nil ? current : nil
            let size = previous?.surveySize(at: overlayZoom) ?? DemandSurvey.districtSize(overlayZoom)
            overlay = await worker.overlay(current.layer, on: paths, size: size,
                filter: loading ? nil : current.filter, previous: previous)
        }
        if loading {
            commutes = .waiting
        } else if let previous = status?.tick, commutes.needsSample(from: previous, to: frame.tick) {
            let (sample, edits) = await worker.commutes()
            if edits != roadEdits {
                roadEdits = edits
                commutes = .waiting
            }
            commutes.receive(sample)
        }
        if let changed { map = changed }
        if let mail = frame.mail { receiveLetters(mail) }
        status = frame
        followLand()
    }

    func load(_ source: Source) {
        guard !loading else { return }
        if case .exitSandbox = source {
            guard sandbox else { return }
        } else if sandbox { return }
        loading = true
        opened += 1
        let owner = cloud.user?.id
        dismissInspection()
        stopDrawing()
        playing = false
        enqueue { [self] in
            defer { loading = false }
            // Enter only after saving the current view and every edit. Leaving needs no disk access.
            if case .sandbox = source {
                try await persist()
                aside = (commutes, roadEdits)
            } else if !sandbox {
                slots = try await worker.slots()
                if map != nil && !saved { try await persist() }
            }
            let (newMap, newStatus, view) = try await worker.load(source, owner: owner)
            choices = await worker.catalogue()
            roadMode = .draw
            road = Session.roads[0]
            paired = false
            pins = RoadPins()
            clipboard = ClipboardTool()
            await display((newMap, newStatus))
            reward = nil
            daily = nil
            goalHelp = GoalHelp()
            land = LandScouting()
            camera = view
            cameraAtSave = view
            if case .unlimited = source, let first = choices.first {
                bar = .building(.place(first.model))
            }
            switch source {
            case .sandbox: sandbox = true
            case .exitSandbox:
                sandbox = false
                if let aside { (commutes, roadEdits) = aside }
                aside = nil
            default: slots = try await worker.slots()
            }
            saved = !sandbox
            if case .restore = source, sceneActive {
                loading = false
                play(at: .normal)
            }
            cloud.sync(self)
        }
    }

    func setBackup(_ id: UUID, enabled: Bool) {
        guard !sandbox, !loading, let owner = cloud.user?.id else { return }
        enqueue { [self] in
            guard cloud.user?.id == owner else { return }
            if enabled && id == slots.first?.id && !saved { try await persist() }
            slots = try await worker.setBackup(id, owner: owner, enabled: enabled)
            if enabled { cloud.sync(self) }
        }
    }

    func confirm(_ slot: Slot) {
        enqueue { [self] in slots = try await worker.confirm(slot) }
    }

    func upload(_ slot: Slot, owner: UUID) async throws -> TownUpload? {
        try await worker.upload(slot, owner: owner)
    }

    func unlockTile(x: Int32, y: Int32, in survey: MapPaths) {
        enqueue { [self] in
            // Ignore a second tap or a request from a town that has since closed.
            guard map === survey, !drawing, !loading else { return }
            map = try await worker.unlockTile(x: x, y: y, revision: survey.snapshot.revision)
            // Land is permanent. Keep road Undo and Redo exactly where they are.
            try await persist()
            cue(.unlock)
        }
    }

    // The sandbox is always free, and without a town there is nothing to switch.
    var hasFreeBuild: Bool { !sandbox && status != nil }

    func setFreeBuild(_ on: Bool) {
        guard hasFreeBuild, !loading, !drawing else { return }
        enqueue { [self] in
            try await display(worker.setFreeBuild(on))
            try await persist()
        }
    }

    func saveCopy(_ name: String) {
        guard !loading, !sandbox, map != nil else { return }
        let owner = cloud.user?.id
        enqueue { [self] in
            slots = try await worker.saveCopy(name, camera: camera, owner: owner)
            cloud.sync(self)
        }
    }

    func deleteLocal(_ slot: Slot, pictures: SavedTowns? = nil) {
        guard !loading, !sandbox else { return }
        enqueue { [self] in
            // Its upload may have ended since the player was asked. The file is still the same.
            let current = slots.first { $0.id == slot.id && $0.file == slot.file }
            slots = try await worker.deleteLocal(current ?? slot)
            // The pictures may still be busy with other towns, and the game must not wait for them.
            if let pictures { Task { [slots] in await pictures.clean(slots) } }
        }
    }

    func rename(_ name: String) {
        guard !loading, !sandbox, map != nil else { return }
        enqueue { [self] in
            slots = try await worker.rename(name)
            cloud.sync(self)
        }
    }

    func export(_ id: UUID) {
        guard !sandbox, !loading else { return }
        enqueue { [self] in
            if id == slots.first?.id && map != nil { try await persist() }
            document = TownDocument(data: try await worker.raw(id))
        }
    }

    // Keep the first deadline even during a long series of pans and pinches.
    // Any earlier edit, autosave or explicit save already includes the view.
    func saveCamera() {
        guard !sandbox, !loading, map != nil, camera != cameraAtSave, cameraSave == nil else { return }
        if saved { saved = false }
        cameraSave = Task { [weak self] in
            do { try await Task.sleep(for: .milliseconds(1500)) } catch { return }
            guard !Task.isCancelled, let self, let pending = cameraSave else { return }
            enqueue {
                guard self.cameraSave == pending else { return }
                try await self.persist()
            }
        }
    }

    private func persist() async throws {
        guard !sandbox else { return }
        cameraSave?.cancel()
        cameraSave = nil
        let previous = cameraAtSave
        cameraAtSave = camera
        saved = false
        do { try await worker.save(cameraAtSave) } catch {
            cameraAtSave = previous
            throw error
        }
        let backedUp = slots.first?.backup != nil
        // A save of a backed-up town is a new file, so say where it is before the views draw again.
        if backedUp { slots = try await worker.slots() }
        // A gesture may have ended while the worker was writing.
        saved = cameraSave == nil
        if backedUp { cloud.schedule(self) }
    }

    func save() {
        enqueue { [self] in
            guard !sandbox else { return }
            try await persist()
            cloud.sync(self)
        }
    }

    func togglePlayback() {
        cue(.pause)
        playing.toggle()
        if !playing { save() }
    }

    func play(at speed: Playback.Speed) {
        guard !holdsClock, !planningAreas, !loading, status != nil else { return }
        if speed != self.speed {
            objectWillChange.send()
            playback.changeSpeed(to: speed)
            if trafficDeadline != nil { trafficDeadline = playback.deadline }
        }
        if !playing { playing = true }
    }

    func play(wait: Playback.Wait = Playback.wait) async {
        while playing && !Task.isCancelled {
            guard !holdsClock, !loading, status != nil else { return }
            let scheduled = playback
            guard let now = try? await wait(scheduled.deadline), playing, !Task.isCancelled else { return }
            enqueue { [self] in
                // Ignore a wake from before a restart or speed change.
                guard playing, !holdsClock, playback == scheduled, let current = status
                else { return }
                let steps = playback.steps(at: now, tick: current.tick)
                let next = playback
                guard steps > 0,
                    let (frame, changed) = await worker.tick(current.buildings, level: current.level, steps: steps)
                else { return }
                if frame.level > current.level {
                    reward = await worker.takeReward()
                    cue(.unlock)
                } else if let changed, let map, changed.snapshot.buildings.count > map.snapshot.buildings.count {
                    cue(.grow)
                }
                // A new level puts away an older day. One that ended with it
                // waits for its window to close.
                if let report = frame.midnight {
                    daily = DailyNotice(report)
                }
                if current.people != frame.people || current.level != frame.level {
                    choices = await worker.catalogue()
                }
                var inspection: (UUID, InspectionDetail?)?
                if let id = inspector.request, inspector.needsRefresh(from: current.tick, to: frame.tick) {
                    inspection = (id, await worker.inspect(.refresh, current: inspector.detail))
                }
                if bar == .buses, let page = transit.page, current.tick / 10 != frame.tick / 10 {
                    let (live, _) = try await worker.buses(.refresh(page), transit)
                    if bar == .buses && transit.page == live.page { transit.receive(live) }
                }
                if let node = junction.panel?.node, !junction.busy, current.tick / 5 != frame.tick / 5 {
                    await followJunction(node)
                }
                await display((changed, frame))
                // No suspension between publishing a vehicle row and its matching poses.
                if let (id, detail) = inspection { inspector.receive(detail, for: id) }
                trafficDeadline = playing && playback == next ? next.deadline : nil
                followSelection()
                saved = false
                if frame.tick.isMultiple(of: Playback.saveInterval) { try await persist() }
            }
            await waitForInput()
        }
    }

    func inspect(_ request: InspectionRequest, back: BuildingReport? = nil) {
        guard bar == .play, !loading, map != nil else { return }
        if letters.reading != nil { letters.reading = nil }
        let id = inspector.begin(request, back: back)
        enqueue { [self] in
            guard inspector.request == id else { return }
            let detail = await worker.inspect(request)
            inspector.receive(detail, for: id)
            await showOwnLinks()
            guard inspector.request == id else { return }
            if let writer = detail?.frame.writer { letters.lastWriter = writer }
            cue(.look)
        }
    }

    // How the people of a building can commute by bus and how they commute now,
    // or nil when nobody commutes. It checks every worker in town, so ask only
    // while the map shows bus demand. It takes its turn in the queue.
    func busReach(of building: BuildingReport) async -> BusReach? {
        await withCheckedContinuation { done in
            enqueue { [self] in done.resume(returning: await worker.busReach(at: building.at)) }
        }
    }

    func dismissInspection() {
        if letters.reading != nil { letters.reading = nil }
        guard inspector.request != nil else { return }
        inspector = Inspector()
        enqueue { [self] in
            _ = await worker.inspect(.clear)
            await showOwnLinks()
        }
    }

    // The freight layer shows only the links of the picked building. A mark on
    // one of the links before goes.
    private func showOwnLinks() async {
        guard let current = overlay, current.layer == .logistics, let map else { return }
        overlay = await worker.overlay(.logistics, on: map, size: 0, filter: current.filter)
    }

    func buses(_ request: Transit.Request) {
        guard !loading, !transit.busy else { return }
        switch request {
        case .open, .performance:
            transit = bar == .buses ? Transit(reopening: transit) : Transit()
            bar = .buses
        default: break
        }
        guard bar == .buses else { return }
        transit.busy = true
        enqueue { [self] in
            defer { transit.busy = false }
            guard bar == .buses else { return }
            let (next, frame) = try await worker.buses(request, transit)
            if bar == .buses { transit = next }
            if let frame {
                await display((nil, frame))
                try await persist()
            }
            cue(next.problem != nil ? .refused : frame != nil ? .place : .choose)
            planLines()
        }
    }

    // Each line goes to the end of the queue, so steps and taps come first.
    private func planLines() {
        guard bar == .buses, let id = transit.pending.first else { return }
        enqueue { [self] in
            guard bar == .buses, transit.pending.contains(id), let route = try await worker.route(of: id),
                  bar == .buses else { return }
            transit.receive(route)
            planLines()
        }
    }

    // Price a draft while the player changes its buses. This makes no sound
    // and never locks the sheet.
    func reviewBusDraft() {
        enqueue { [self] in
            guard bar == .buses, let draft = transit.draft else { return }
            let (next, _) = try await worker.buses(.preview, transit)
            guard bar == .buses, transit.draft?.proposal == draft.proposal else { return }
            transit.plan = next.plan
            transit.quote = next.quote
            transit.schedule = next.schedule
        }
    }

    func toggleMenu() {
        bar = bar == .menu ? .play : .menu
    }

    func street(_ choice: RoadChoice = Session.roads[0], paired: Bool = false, mode: RoadMode = .draw,
                block: Int = 64, spacing: Int = 60) {
        let paired = paired && mode == .draw
        guard !loading, let status, choice.level <= status.level, !paired || choice.divided else { return }
        // A divided highway snaps to its median. Keep the pin only when
        // the next road uses the same kind of anchor.
        if bar == .street && roadMode == .draw && mode == .draw && self.paired == paired {
            cancelTouch()
        } else {
            clearStart()
        }
        roadMode = mode
        if mode == .grid { blockSize = block }
        if mode == .parallel { parallelSpacing = spacing }
        road = choice
        self.paired = paired
        bar = .street
        enqueue { [self] in
            options.busLanes = min(choice.maxBusLanes, options.busLanes)
            if choice.backward != 0 || paired { options.flipped = false }
            try await worker.select(choice, paired: paired)
        }
    }

    // Drop stale motion, never a release. Read the pin inside the queue so
    // quick taps extend the street that the preceding tap actually built.
    func touch(_ stroke: Stroke, ended: Bool) {
        guard !loading else { return }
        if bar == .buses {
            if ended { buses(.tap(stroke)) }
            return
        }
        guard drawing else { return }
        if bar == .street && roadMode == .upgrade && pendingRoad != nil { return }
        if bar == .street && roadMode.ramp {
            aimRamp(stroke, ended: ended)
            return
        }
        if bar == .clipboard {
            guard !clipboard.busy else { return }
            previewClipboard(clipboard.touch(stroke, ended: ended), feedback: ended)
            return
        }
        generation += 1
        if ended {
            gesture += 1
            // Clear the estimate with the finger, before the queued edit runs.
            if site != nil { site = nil }
        }
        let request = generation
        let contact = gesture
        let tool = buildingTool
        if rowBuilt != nil { rowBuilt = nil }
        if case .place(let model) = tool, row != nil || stroke.slides {
            extendRow(of: model, stroke, ended: ended)
            return
        }
        let picking = bar == .junction
        let choice = layoutRequest
        let layoutSite = choice.map { _ in LayoutSite(layoutChoice, stroke, degrees: interchangeDegrees) }
        if ended, let layoutSite { interchangeDegrees = layoutSite.degrees }
        if layout.released { layout.released = false }
        let mode = roadMode
        let block = blockSize
        if pendingRoad != nil { pendingRoad = nil }
        if brush.released { brush = TrafficBrush() }
        let removing = bar == .removeRoad
        if removing {
            inspectedRemoval = nil
            if removal != nil { removal = nil }
            if selection != nil { selection = nil }
        }
        let median = paired
        if notice != nil { notice = nil }
        enqueue { [self] in
            guard ended || request == generation else { return }
            if ended { snapped = false }
            if removing {
                guard request == generation else { return }
                // A road can be within finger reach even in the middle of a home.
                let plot = stroke.orbitRoad == nil || stroke.orbitBuilding ? await worker.pick(stroke.point) : nil
                let segment = plot == nil ? await worker.roadRemoval(stroke) : nil
                guard contact == gesture, bar == .removeRoad else { return }
                if ended {
                    guard request == generation else { return }
                    plotPreview = nil
                    removalPreview = nil
                    selection = plot
                    removal = segment
                    let missed = plot == nil && segment == nil
                    cue(missed ? .refused : .choose)
                    notice = missed ? "Tap a building or road" : nil
                } else {
                    if plotPreview?.key != plot?.key { plotPreview = plot }
                    if removalPreview?.road != segment?.road { removalPreview = segment }
                }
                return
            }
            if let choice, let layoutSite {
                guard request == generation else { return }
                let draft = await worker.previewLayout(choice, site: layoutSite)
                guard contact == gesture, request == generation || !ended else { return }
                layout = LayoutTool(preview: draft, released: ended, site: layoutSite)
                if ended { cue(layout.canBuild ? .choose : .refused) }
                return
            }
            if picking {
                guard bar == .junction, request == generation, let map else { return }
                let node = JunctionSelection.nearest(stroke, in: map.snapshot.junctions)
                if !ended {
                    if junction.hover != node { junction.hover = node }
                } else if let node {
                    let panel = await worker.junction(node)
                    if bar == .junction && request == generation {
                        junction = JunctionSelection(panel: panel)
                        cue(panel == nil ? .refused : .choose)
                    }
                } else {
                    junction.hover = nil
                    cue(.refused)
                    notice = "Tap a highlighted junction"
                }
                return
            }
            let point = stroke.point
            if let tool {
                try await buildingTouch(tool, point: point, ended: ended, request: request)
                return
            }
            if mode == .clearTraffic {
                let path = stroke.roadPath
                let hits = stroke.orbitRoad == nil
                    ? await worker.trafficBrush(path, commit: false)
                    : await worker.trafficBrushLevels(path)
                guard contact == gesture, !ended || request == generation else { return }
                brush = stroke.orbitRoad == nil
                    ? TrafficBrush(path: path, vehicles: hits, released: ended)
                    : TrafficBrush(path: path, triples: hits, released: ended)
                if ended {
                    cue(hits.isEmpty ? .refused : .choose)
                    if hits.isEmpty { notice = "No vehicles here" }
                }
                return
            }
            if mode != .draw {
                let edit: RoadEdit
                if mode == .grid {
                    guard let layout = grid.edit(to: point, block: block) else {
                        let valid = grid.point(at: point, ended: ended)
                        if ended {
                            cue(valid ? .roadStart : .refused)
                            notice = valid ? nil : "Make the first side at least 12 m long"
                        }
                        return
                    }
                    edit = layout
                } else {
                    edit = stroke.orbitEdit(mode, pin: roadPin)
                }
                if mode.confirms {
                    let reach = roadPin?.reach ?? stroke.reach
                    let plan = await worker.changeRoad(edit, reach: reach, commit: false)
                    guard contact == gesture, request == generation else { return }
                    if mode.widening, ended, let plan, plan.allowed, plan.roads.isEmpty, let pin = plan.anchor {
                        roadPin = pin
                        roadPlan = nil
                        cue(.choose)
                        return
                    }
                    roadPlan = plan
                    if ended {
                        if plan?.allowed == true { pendingRoad = (edit, reach) }
                        cue(pendingRoad == nil ? .refused : .choose)
                    }
                    return
                }
                let plan = await worker.changeRoad(edit, reach: roadPin?.reach ?? stroke.reach, commit: ended)
                if !ended {
                    if contact == gesture { roadPlan = plan }
                    return
                }
                roadPlan = nil
                if let plan, plan.allowed, plan.roads.isEmpty, let pin = plan.anchor {
                    roadPin = pin
                    cue(.choose)
                } else if plan?.allowed == true {
                    roadPin = nil
                    if mode == .grid { grid = RoadGrid() }
                    try await finishEdit(mode == .grid ? .roadBuilt : .upgrade)
                } else if request == generation {
                    cue(.refused)
                    notice = plan?.note ?? "Choose a road"
                }
                return
            }
            // Once Rust has started, show the result until the next one
            // arrives. A fast drag can otherwise starve every preview.
            // Never show it after a release, cancellation or tool change.
            var drawingOptions = options
            var origin = start
            if origin == nil {
                let direct = stroke.drawsFromOrigin && !median && road.group != 2
                let snap = await worker.target(direct ? stroke.origin : point, reach: stroke.reach, options: options.settings)
                guard ended || contact == gesture else { return }
                guard let snap, snap.allowed else {
                    target = ended ? nil : snap
                    if ended {
                        cue(.refused)
                        notice = snap?.note ?? "Choose a starting point"
                    }
                    return
                }
                let pin = CGPoint(x: CGFloat(snap.x), y: CGFloat(snap.y))
                if direct {
                    drawingOptions.pin(snap.level)
                    origin = pin
                    if target != nil { target = nil }
                } else if ended {
                    target = nil
                    options.pin(snap.level)
                    self.start = pin
                    cue(.roadStart)
                    notice = nil
                    return
                } else {
                    target = snap
                    highlightSnap(stroke.dragged && (snap.snapped || !snap.guides.isEmpty))
                    return
                }
            }
            guard let start = origin else { return }
            // Dragging back cancels. A tap near the pin can still close a
            // gap if it lands on a different road, even after zooming out.
            let near = stroke.near(start)
            // A snap can move the start sideways. Measure a traced bow
            // against the finger path so that offset never creates a bend.
            let shape = drawingOptions.shape(stroke, from: self.start ?? stroke.origin)
            let draft: StreetPreview?
            if near && (stroke.dragged || median || point == start) {
                draft = nil
            } else {
                let distance = Float(hypot(point.x - start.x, point.y - start.y))
                let reach = near ? min(stroke.reach, distance / 2) : stroke.reach
                draft = await worker.preview(start, point, reach: reach, shape: shape, options: drawingOptions)
            }
            guard ended || contact == gesture else { return }
            if near && (draft?.allowed != true || draft?.snapped != true) {
                snapped = false
                preview = nil
                corner = nil
                if ended && !stroke.dragged {
                    self.start = nil
                    options.stop()
                }
                return
            }
            if !ended {
                preview = draft
                highlightSnap(stroke.dragged && draft?.onGuide == true)
                let control: CGPoint? = if case .bend(let x, let y) = shape {
                    CGPoint(x: CGFloat(x), y: CGFloat(y))
                } else { nil }
                if corner != control { corner = control }
                return
            }
            preview = nil
            corner = nil
            guard let draft, draft.allowed, draft.line.count >= 4 else {
                cue(.refused)
                notice = draft?.summary ?? "Move the endpoint"
                if self.start == nil {
                    self.start = start
                    options = drawingOptions
                }
                return
            }
            try await display(worker.buildStreet(draft.id))
            let end = pins.record(draft, start: start, paired: median, kind: options.pinKind)
            self.start = end.point
            options.restore(end, oneWay: singleOneWay)
            cue(.roadBuilt)
            notice = nil
            try await persist()
        }
    }

    func confirmRoad() {
        guard bar == .street, let (edit, reach) = pendingRoad else { return }
        let cutting = roadMode.cutting || roadMode == .removeLane
        roadPin = nil
        pendingRoad = nil
        roadPlan = nil
        enqueue { [self] in
            let plan = await worker.changeRoad(edit, reach: reach, commit: true)
            guard plan?.allowed == true else {
                notice = plan?.note ?? "Choose a road"
                cue(.refused)
                return
            }
            try await finishEdit(cutting ? .demolish : .roadBuilt)
        }
    }

    func clearTraffic() {
        guard bar == .street, roadMode == .clearTraffic, brush.canClear else { return }
        let path = brush.path
        brush = TrafficBrush()
        enqueue { [self] in
            guard !(await worker.trafficBrush(path, commit: true)).isEmpty else { return }
            // The brush clears trips. Recording a road pin here would offset Undo.
            cue(.demolish)
            try await display(worker.snapshot())
            try await persist()
        }
    }

    func backRoad() {
        if bar == .removeRoad, let origin = inspectedRemoval {
            stopDrawing()
            inspect(.entity(id: origin.id))
            inspector.expanded = origin.expanded
            inspector.people = origin.people
        } else if bar == .street && roadMode == .grid && grid.axis != nil {
            cancelTouch()
            enqueue { [self] in grid.axis = nil }
        } else {
            clearStart()
        }
    }

    func removeRoads() {
        clearStart()
        bar = .removeRoad
    }

    func removeSelectedRoad() {
        guard bar == .removeRoad, let selected = removal else { return }
        removal = nil
        enqueue { [self] in
            try await worker.remove(selected)
            try await finishEdit(.demolish)
        }
    }

    func openClipboard() {
        guard !loading, map != nil else { return }
        clearStart()
        roadMode = .draw
        bar = .clipboard
    }

    func previewClipboard(_ target: ClipboardTarget?, feedback: Bool = false) {
        generation += 1
        let request = generation
        if !clipboard.moving {
            gesture += 1
            clipboard.preview = nil
        }
        let contact = gesture
        guard let target else { return }
        enqueue { [self] in
            guard request == generation, bar == .clipboard else { return }
            let draft = await worker.previewClipboard(target)
            // While dragging a large copy, show each finished preview. A
            // release or a pinch invalidates all motion from that contact.
            guard contact == gesture, bar == .clipboard else { return }
            clipboard.preview = draft
            if feedback { cue(draft?.allowed == true ? .choose : .refused) }
        }
    }

    func commitClipboard(_ action: ClipboardAction) {
        guard bar == .clipboard, !clipboard.busy, let draft = clipboard.preview else { return }
        clipboard.busy = true
        enqueue { [self] in
            defer { clipboard.busy = false }
            guard bar == .clipboard, clipboard.preview?.id == draft.id else { return }
            try await worker.commitClipboard(action, id: draft.id)
            clipboard.contents = draft.summary
            clipboard.reset(pasting: bar == .clipboard)
            if action == .copy { cue(.choose) }
            else { try await finishEdit(action == .cut ? .demolish : .place) }
        }
    }

    func chooseLayout(_ choice: LayoutChoice, previewOnly: Bool = false) {
        guard !loading, let status, choice.level <= status.level || (previewOnly && choice.interchange) else { return }
        clearStart()
        roadMode = .draw
        bar = .layout(choice.index)
    }

    func buildLayout() {
        if let choice = layoutChoice, choice.level > (status?.level ?? 1) { return }
        guard layout.canBuild, let draft = layout.preview else { return }
        layout = LayoutTool()
        interchangeDegrees = 0
        enqueue { [self] in
            try await worker.buildLayout(draft.id)
            try await finishEdit(.roadBuilt)
        }
    }

    func junctions() {
        clearStart()
        bar = .junction
    }

    func changeJunction(_ edit: JunctionEdit) {
        guard bar == .junction, let panel = junction.panel, !junction.busy else { return }
        junction.busy = true
        enqueue { [self] in
            defer { junction.busy = false }
            guard await worker.apply(edit, to: panel) else {
                cue(.refused)
                junction.refused(edit, at: panel)
                return
            }
            try await finishEdit(.sign, junction: panel.node)
        }
    }

    private func refreshJunction(_ node: UInt32) async {
        let updated = await worker.junction(node)
        if junction.panel?.node == node {
            junction.panel = updated
            junction.message = nil
            if junction.lights != nil { await readLights(node, opening: false) }
        }
    }

    // What the lights do now, from the moment the player opens them.
    func watchLights() {
        guard let node = junction.panel?.node else { return }
        enqueue { [self] in await readLights(node, opening: true) }
    }

    // Its queues and lights change while the town runs behind the panel.
    private func followJunction(_ node: UInt32) async {
        let updated = await worker.junction(node)
        if junction.panel?.node == node, let updated { junction.panel = updated }
        if junction.lights != nil { await readLights(node, opening: false) }
    }

    private func readLights(_ node: UInt32, opening: Bool) async {
        let now = await worker.lights(node, opening: opening)
        if junction.panel?.node == node, junction.lights != now { junction.lights = now }
    }

    func buildings(_ tool: BuildingTool) {
        clearStart()
        bar = .building(tool)
    }

    private func extendRow(of model: UInt32, _ stroke: Stroke, ended: Bool) {
        if site != nil { site = nil }
        if notice != nil { notice = nil }
        // A row starts where the finger came down.
        let draft = row ?? RowDraft(from: stroke.origin)
        if row == nil { row = draft }
        draft.path.append(stroke.point)
        enqueue { [self] in
            // Take what came meanwhile too.
            let places = draft.take()
            guard !places.isEmpty else { return }
            let (latest, update) = try await worker.extendRow(places, model: model)
            if row === draft, let latest {
                objectWillChange.send()
                draft.chips = latest.chips
            }
            guard let update else { return }
            cue(.place)
            await display(update)
            choices = await worker.catalogue()
        }
        if ended { endRow() }
    }

    // What is up stays, and one undo takes the whole row away again.
    private func endRow() {
        row = nil
        enqueue { [self] in
            guard let words = await worker.endRow() else { return }
            try await finishEdit(nil)
            rowBuilt = words
            AccessibilityNotification.Announcement(words).post()
        }
    }

    private func buildingTouch(_ tool: BuildingTool, point: CGPoint, ended: Bool, request: Int) async throws {
        let model: UInt32
        let source: BuildingTarget?
        switch tool {
        case .place(let choice):
            model = choice
            source = nil
        case .move, .remove:
            if tool == .move, let selected = selection {
                model = selected.plot.model
                source = selected
                break
            }
            guard ended else { return }
            let picked = await worker.pick(point)
            guard bar == .building(tool) else { return }
            selection = picked
            cue(picked == nil ? .refused : .choose)
            notice = picked == nil ? "Tap a building" : nil
            return
        }
        let result = await worker.site(point, model: model, source: source, commit: ended)
        if !ended {
            if request == generation { site = result }
            return
        }
        guard let result, result.allowed else {
            if request == generation {
                cue(.refused)
                notice = result?.note ?? "Choose another spot"
            }
            return
        }
        try await finishEdit(.place)
    }

    func demolishInspectedBuilding() {
        guard bar == .play, let building = inspector.detail?.building else { return }
        let origin = (building.id, inspector.expanded, inspector.people)
        removeRoads()
        let request = generation
        enqueue { [self] in
            let target = await worker.pick(building.at)
            guard request == generation else { return }
            guard target?.key == building.id else {
                notice = "Building changed. Select it again."
                return
            }
            inspectedRemoval = origin
            selection = target
        }
    }

    func removeSelected() {
        guard bar == .building(.remove) || bar == .removeRoad, let selected = selection else { return }
        inspectedRemoval = nil
        selection = nil
        enqueue { [self] in
            try await worker.remove(selected)
            try await finishEdit(.demolish)
        }
    }

    private func finishEdit(_ feedback: GameCue?, junction node: UInt32? = nil) async throws {
        if let feedback { cue(feedback) }
        try await display(worker.snapshot())
        if let node { await refreshJunction(node) }
        else { choices = await worker.catalogue() }
        pins.record()
        selection = nil
        notice = nil
        try await persist()
    }

    // A second finger can interrupt a drag over an already confirmed target.
    // Keep only selections that can be validated again when the player applies them.
    func previousConfirmation() -> (() -> Void)? {
        if bar == .removeRoad, selection != nil || removal != nil {
            return { [selection, removal, inspectedRemoval] in
                self.selection = selection
                self.removal = removal
                self.inspectedRemoval = inspectedRemoval
            }
        }
        if bar == .street, let pendingRoad {
            return { [roadPlan] in
                self.pendingRoad = pendingRoad
                self.roadPlan = roadPlan
            }
        }
        if bar == .street, brush.canClear { return { [brush] in self.brush = brush } }
        return nil
    }

    func cancelTouch(navigating: Bool = false) {
        rowBuilt = nil
        if row != nil { endRow() }
        inspectedRemoval = nil
        if !navigating { interchangeDegrees = 0 }
        if roadMode.ramp { ramp = RampTool() }
        snapped = false
        if bar == .removeRoad && selection != nil { selection = nil }
        if plotPreview != nil { plotPreview = nil }
        if removalPreview != nil { removalPreview = nil }
        if removal != nil { removal = nil }
        if layout.preview != nil { layout = LayoutTool() }
        if junction.hover != nil { junction.hover = nil }
        site = nil
        generation += 1
        gesture += 1
        target = nil
        if pendingRoad != nil { pendingRoad = nil }
        roadPlan = nil
        if grid.hover != nil { grid.hover = nil }
        if !brush.path.isEmpty { brush = TrafficBrush() }
        preview = nil
        corner = nil
        notice = nil
        enqueue { [self] in await worker.cancel() }
        if bar == .clipboard {
            clipboard.moving = false
            clipboard.hover = nil
            previewClipboard(clipboard.target)
        }
    }

    var showsRoadHeights: Bool {
        bar == .street && roadMode == .draw && canElevate && !loading
    }

    func chooseRoadHeight(_ level: Int32) {
        guard showsRoadHeights, (0...2).contains(level) else { return }
        cancelTouch()
        // Let any released stroke finish before setting the next destination.
        enqueue { [self] in
            guard showsRoadHeights else { return }
            options.level = level
            cue(.choose)
        }
    }

    func clearStart(resetOptions: Bool = false) {
        junction = JunctionSelection()
        cancelTouch()
        selection = nil
        enqueue { [self] in
            start = nil
            if resetOptions { options = RoadOptions() } else { options.stop() }
            roadPin = nil
            grid = RoadGrid()
            selection = nil
            notice = nil
        }
    }

    func stopDrawing() {
        if bar == .buses { transit = Transit() }
        bar = .play
        clearStart(resetOptions: true)
    }

    func undo() { replay(redo: false) }
    // Undo only while `current` still holds when its turn comes.
    func undo(while current: @escaping () -> Bool) { replay(redo: false, while: current) }
    func redo() { replay(redo: true) }

    private func replay(redo: Bool, while current: @escaping () -> Bool = { true }) {
        guard redo ? canRedo : canUndo, !junction.busy, !clipboard.busy else { return }
        if bar == .clipboard { clipboard.reset(pasting: clipboard.pasting) }
        // The town runs on behind the panel of a junction, also after an Undo.
        if junction.panel == nil { playing = false }
        dismissInspection()
        cancelTouch()
        selection = nil
        let resume = bar == .street && roadMode == .draw
        let node = junction.panel?.node
        if node != nil { junction.busy = true }
        enqueue { [self] in
            defer { if node != nil { junction.busy = false } }
            roadPin = nil
            grid = RoadGrid()
            guard current(), let status, redo ? status.canRedo : status.canUndo else { return }
            try await display(worker.replay(redo: redo))
            if bar == .buses { buses(.open) }
            cue(.undo)
            if let node { await refreshJunction(node) }
            choices = await worker.catalogue()
            selection = nil
            let pin = pins.replay(redo: redo, paired: paired)
            start = resume ? pin?.point : nil
            if resume, let pin {
                // Undo moves the pin back, but the next endpoint still
                // targets the level the player chose for the climb.
                let destination = options.level
                options.restore(pin, oneWay: singleOneWay)
                if !redo { options.level = destination }
            } else {
                options.stop()
            }
            notice = nil
            try await persist()
        }
    }
}

private extension Worker {
    func areaReport(revision: UInt32) throws -> AreaReport {
        guard let town else { throw EditError() }
        var report = try AreaReport.read(town.game.notedAreas())
        report.townID = town.id
        report.revision = revision
        return report
    }

    func applyAreas(_ edit: AreaEdit) throws {
        guard let town, edit.report.townID == town.id, let revision = edit.report.revision else { throw EditError() }
        let data = String(decoding: try JSONEncoder().encode(edit.areas), as: UTF8.self)
        let reason = town.game.setAreas(data: data, revision: revision)
        guard reason.isEmpty else { throw AreaError(reason: reason) }
    }
}

extension Session {
    func areaReport() async throws -> AreaReport {
        await waitForInput()
        guard let map else { throw EditError() }
        return try await worker.areaReport(revision: map.snapshot.revision)
    }

    func applyAreas(_ edit: AreaEdit) async throws -> AreaReport {
        try await withCheckedThrowingContinuation { result in
            enqueue { [self] in
                do {
                    guard !loading, bar == .menu else { throw EditError() }
                    try await worker.applyAreas(edit)
                    try await finishEdit(.place)
                    guard let map else { throw EditError() }
                    result.resume(returning: try await worker.areaReport(revision: map.snapshot.revision))
                } catch {
                    cue(.refused)
                    result.resume(throwing: error)
                }
            }
        }
    }
}

private extension Worker {
    // The site to mark for a building in the deck, and the card of a tile. With
    // no tile, the card that the town needs first.
    func land(_ tile: LandTile?) -> (LandSite?, LandScout?) {
        guard let game = town?.game else { return (nil, nil) }
        var guide: LandSite?
        switch game.landOffer() {
        case .relief(let scout) where tile == nil || tile == scout.tile: return (nil, scout)
        case .site(let site): guide = site
        default: break
        }
        return (guide, tile.flatMap { game.scoutTile(x: $0.x, y: $0.y) })
    }

    func change(_ action: LandAction, on card: LandScout) -> String {
        guard let game = town?.game else { return EditError().localizedDescription }
        switch action {
        case .buy: return game.buyTile(x: card.x, y: card.y, revision: card.revision, level: card.level)
        case .advance: return game.advanceLand(x: card.x, y: card.y, revision: card.revision, level: card.level)
        case .exchange(let old):
            return game.exchangeTile(x: old.x, y: old.y, scoutedX: card.x, scoutedY: card.y,
                                     revision: card.revision, level: card.level)
        }
    }
}

// What LandScouting.swift needs of the queue and the worker.
extension Session {
    func queueLand(_ action: @escaping @MainActor () async throws -> Void) { enqueue(action) }

    func surveyLand(_ tile: LandTile?) async -> (LandSite?, LandScout?) { await worker.land(tile) }

    func commitLand(_ action: LandAction, on card: LandScout) async -> String { await worker.change(action, on: card) }

    // Show the changed land, then save it.
    func finishLand(undoable: Bool, then: () async -> Void) async throws {
        try await display(worker.snapshot())
        choices = await worker.catalogue()
        // A purchase is for good. Keep road Undo and Redo where they are.
        if undoable { pins.record() }
        await then()
        cue(.unlock)
        try await persist()
    }
}

// A card can outlive a queued map change. Recheck the segment before
// offering a removal, pin or upgrade. Opening a tool never commits an edit.
extension Session {
    func editInspectedRoad(_ action: InspectedRoadAction) {
        guard !loading, bar == .play, let road = inspector.detail?.frame.road,
              let point = inspector.pickedPoint else { return }
        var stroke = Stroke(point, zoom: camera?.zoom ?? 1)
        if map?.snapshot.orbit != nil { stroke.orbitRoad = road.road }
        let reach = stroke.reach
        let edit: RoadEdit?
        switch action {
        case .remove:
            removeRoads()
            edit = nil
        case .upgrade(let choice):
            guard let status, choice.level <= status.level else { return }
            street(choice, mode: .upgrade)
            edit = stroke.orbitEdit(.upgrade, pin: nil)
        case .removeLane:
            street(mode: .removeLane)
            edit = stroke.orbitEdit(.removeLane, pin: nil)
        case .addLane, .reshape:
            street(mode: action == .addLane ? .addLane : .reshape)
            edit = stroke.orbitEdit(roadMode, pin: nil)
        }
        let request = generation
        enqueue { [self] in
            let segment = await worker.roadRemoval(stroke)
            guard request == generation else { return }
            guard segment?.road == road.road else {
                notice = "Road changed. Select it again."
                return
            }
            guard let edit else {
                removal = segment
                return
            }
            let plan = await worker.changeRoad(edit, reach: reach, commit: false)
            guard request == generation else { return }
            guard let plan, plan.allowed else {
                notice = plan?.note ?? "Choose a road"
                return
            }
            if roadMode == .upgrade || roadMode == .removeLane {
                roadPlan = plan
                pendingRoad = (edit, reach)
            } else {
                roadPin = plan.anchor
            }
        }
    }
}

extension Session {
    func aimRamp(_ stroke: Stroke, ended: Bool, road: UInt32? = nil) {
        guard bar == .street, roadMode.ramp else { return }
        generation += 1
        let request = generation
        let entering = roadMode == .entrance
        ramp.canBuild = false
        enqueue { [self] in
            guard request == generation, let map else { return }
            let picking = ramp.site == nil
            guard let site = ramp.site ?? RampSite.nearest(stroke, on: map.snapshot.rampKerbs, road: road) else {
                preview = nil
                ramp = RampTool(problem: "Choose a highlighted edge away from slopes and junctions")
                if ended { cue(.refused) }
                return
            }
            let end = picking ? site.suggestion(entering: entering) : stroke.point
            let (draft, problem) = await worker.previewRamp(site, end: end, reach: stroke.reach, entering: entering)
            guard request == generation else { return }
            preview = draft
            ramp = RampTool(site: ended || !picking ? site : nil, problem: problem, canBuild: ended && problem == nil)
            if ended { cue(problem == nil ? .choose : .refused) }
        }
    }

    func restoreRamp(_ site: RampSite, end: CGPoint?, zoom: CGFloat) {
        guard bar == .street, roadMode.ramp else { return }
        ramp = RampTool(site: site)
        let point = end ?? site.suggestion(entering: roadMode == .entrance)
        aimRamp(Stroke(point, zoom: zoom), ended: true)
    }

    func buildRamp() {
        guard bar == .street, roadMode.ramp, ramp.canBuild, let draft = preview else { return }
        ramp = RampTool()
        preview = nil
        enqueue { [self] in
            try await display(worker.buildStreet(draft.id))
            pins.record()
            cue(.roadBuilt)
            try await persist()
        }
    }
}
