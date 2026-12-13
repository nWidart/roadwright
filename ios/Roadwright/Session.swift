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
    case example
}

// One worker owns the game and all disk access. No timer runs while a
// street is being drawn, so a release can use the same plan as its preview.
private actor Worker {
    let store: TownStore
    init(store: TownStore) { self.store = store }
    var town: Town?

    func load(_ source: Source) throws -> (MapPaths, Status, Camera?) {
        let next: Town
        switch source {
        case .resume:
            if let saved = try store.resume() { next = saved } else { return try load(.example) }
        case .example:
            guard let url = Bundle.main.url(forResource: "River", withExtension: "json") else {
                throw TownError.damaged
            }
            next = try store.add(Data(contentsOf: url))
        case .slot(let id): next = try store.open(id)
        case .file(let url):
            let scoped = url.startAccessingSecurityScopedResource()
            defer { if scoped { url.stopAccessingSecurityScopedResource() } }
            let handle = try FileHandle(forReadingFrom: url)
            defer { try? handle.close() }
            guard let data = try handle.read(upToCount: TownStore.limit + 1) else {
                throw TownError.damaged
            }
            next = try store.add(data)
        }
        town = next
        return (MapPaths(next.game.map()), next.game.advance(steps: 0), next.camera)
    }

    func slots() throws -> [Slot] { try store.slots() }
    func raw(_ id: UUID) throws -> Data { try store.raw(id) }

    func save(_ camera: Camera?) throws {
        guard var current = town else { return }
        current.camera = camera
        try store.save(current)
        town = current
    }

    func target(_ point: CGPoint, reach: Float) -> StreetTarget? {
        town?.game.streetTarget(x: Float(point.x), y: Float(point.y), reach: reach)
    }

    func preview(_ a: CGPoint, _ b: CGPoint, reach: Float, shape: StreetShape) -> StreetPreview? {
        town?.game.previewStreet(
            startX: Float(a.x), startY: Float(a.y), x: Float(b.x), y: Float(b.y), reach: reach,
            shape: shape)
    }

    func cancel() { town?.game.cancelStreet() }

    func edit(_ id: UInt64?) throws -> (MapPaths, Status) {
        guard let game = town?.game else { throw EditError() }
        let changed = if let id { game.buildStreet(id: id) } else { game.undoStreet() }
        guard changed else { throw EditError() }
        return (MapPaths(game.map()), game.advance(steps: 0))
    }

    func tick(_ buildings: UInt32) -> (Status, MapPaths?)? {
        guard let game = town?.game else { return nil }
        let status = game.advance(steps: 1)
        return (status, status.buildings == buildings ? nil : MapPaths(game.map()))
    }
}

private struct EditError: LocalizedError {
    var errorDescription: String? { "The street changed. Try placing it again." }
}

@MainActor
final class Session: ObservableObject {
    @Published var slots: [Slot] = []
    @Published var map: MapPaths?
    @Published var status: Status?
    @Published var camera: Camera? {
        didSet { if drawing { saved = false } }
    }
    @Published var target: StreetTarget?
    @Published var corner: CGPoint?
    @Published var notice: String?
    private var undoStarts: [CGPoint] = []
    @Published var playing = false
    enum Bar { case play, menu, street }
    @Published private(set) var bar = Bar.play
    var drawing: Bool { bar == .street }
    var canUndo: Bool { status?.canUndo == true && !loading }
    @Published var start: CGPoint?
    @Published var preview: StreetPreview?
    @Published var error: String?
    @Published var document: TownDocument?
    @Published var loading = false
    @Published var saved = true
    private let worker: Worker
    private var last: Task<Void, Never>?
    private var generation = 0

    init(
        store: TownStore = TownStore(
            directory: URL.applicationSupportDirectory.appendingPathComponent("Towns"))
    ) {
        worker = Worker(store: store)
    }

    func waitForInput() async { await last?.value }

    // Keep gestures, background saves and file changes in submission order.
    private func enqueue(_ action: @escaping @MainActor () async throws -> Void) {
        let previous = last
        last = Task {
            await previous?.value
            do { try await action() } catch {
                playing = false
                self.error = error.localizedDescription
            }
        }
    }

    func load(_ source: Source) {
        guard !loading else { return }
        loading = true
        stopDrawing()
        playing = false
        enqueue { [self] in
            defer { loading = false }
            slots = try await worker.slots()
            if map != nil && !saved { try await persist() }
            let (newMap, newStatus, view) = try await worker.load(source)
            undoStarts.removeAll()
            map = newMap
            status = newStatus
            camera = view
            slots = try await worker.slots()
            saved = true
        }
    }

    func export(_ id: UUID) {
        playing = false
        enqueue { [self] in
            if id == slots.first?.id && map != nil { try await persist() }
            document = TownDocument(data: try await worker.raw(id))
        }
    }

    private func persist() async throws {
        saved = false
        try await worker.save(camera)
        saved = true
    }

    func save() { enqueue { [self] in try await persist() } }

    func play() async {
        while playing && !Task.isCancelled {
            do { try await Task.sleep(for: .milliseconds(100)) } catch { return }
            guard playing, let current = status else { return }
            enqueue { [self] in
                guard playing, !drawing, let (frame, changed) = await worker.tick(current.buildings) else {
                    return
                }
                status = frame
                if let changed { map = changed }
                saved = false
                if frame.tick.isMultiple(of: 100) { try await persist() }
            }
            await waitForInput()
        }
    }

    func toggleMenu() {
        playing = false
        bar = bar == .menu ? .play : .menu
    }

    func street() {
        playing = false
        bar = .street
    }

    // Drop stale motion, never a release. Read the pin inside the queue so
    // quick taps extend the street that the preceding tap actually built.
    func touch(_ stroke: Stroke, ended: Bool) {
        guard drawing && !loading else { return }
        generation += 1
        let request = generation
        notice = nil
        enqueue { [self] in
            guard ended || request == generation else { return }
            let point = stroke.point
            guard let start else {
                let snap = await worker.target(point, reach: stroke.reach)
                guard ended || request == generation else { return }
                if ended {
                    target = nil
                    if let snap, snap.allowed {
                        self.start = CGPoint(x: CGFloat(snap.x), y: CGFloat(snap.y))
                        notice = nil
                    } else {
                        notice = snap?.note ?? "Choose a starting point"
                    }
                } else {
                    target = snap
                }
                return
            }
            if stroke.near(start) {
                preview = nil
                corner = nil
                if ended && !stroke.dragged { self.start = nil }
                return
            }
            let shape = stroke.shape(from: start)
            let draft = await worker.preview(start, point, reach: stroke.reach, shape: shape)
            guard ended || request == generation else { return }
            if !ended {
                preview = draft
                if case .bend(let x, let y) = shape {
                    corner = CGPoint(x: CGFloat(x), y: CGFloat(y))
                } else {
                    corner = nil
                }
                return
            }
            preview = nil
            corner = nil
            guard let draft, draft.allowed, draft.line.count >= 4 else {
                notice = draft?.note ?? "Move the endpoint"
                return
            }
            (map, status) = try await worker.edit(draft.id)
            undoStarts.append(draft.line.point(0))
            self.start = draft.line.point(draft.line.count - 2)
            notice = nil
            try await persist()
        }
    }

    func cancelTouch() {
        generation += 1
        target = nil
        preview = nil
        corner = nil
        notice = nil
        enqueue { [self] in await worker.cancel() }
    }

    func clearStart() {
        cancelTouch()
        enqueue { [self] in
            start = nil
            notice = nil
        }
    }

    func stopDrawing() {
        bar = .play
        clearStart()
    }

    func undo() {
        guard canUndo else { return }
        playing = false
        cancelTouch()
        let resume = drawing
        enqueue { [self] in
            guard status?.canUndo == true else { return }
            (map, status) = try await worker.edit(nil)
            let previous = undoStarts.popLast()
            start = resume ? previous : nil
            notice = nil
            try await persist()
        }
    }
}
