import UIKit

// The ground of the flat map: everything but traffic, tools and labels.
// Other threads paint it into square pictures. Here they are only moved and
// stretched under the camera, so a pan costs the same over a town as over a
// field.
//
// Three sheets of tiles lie on top of each other. The base covers the whole
// town at one modest sharpness. The detail has the exact sharpness of the
// camera, for the view and one tile around it. While a new detail is on its
// way, the last one stays.
@MainActor
final class FlatMapView: UIView {
    private struct Entry {
        let layer: CALayer
        var signature: Int
        // The state of the town that the picture was last checked against.
        var state: Int
    }

    private final class Sheet {
        let grid: FlatGrid
        let layer = CALayer()
        var entries: [FlatGrid.Tile: Entry] = [:]

        init(_ grid: FlatGrid, screenScale: CGFloat) {
            self.grid = grid
            layer.anchorPoint = .zero
            layer.contentsScale = screenScale
        }

        func covers(_ tiles: [FlatGrid.Tile]) -> Bool { tiles.allSatisfy { entries[$0] != nil } }
    }

    private struct Batch {
        let sheet: Sheet
        let isBase: Bool
        let state: Int
        let tiles: [(tile: FlatGrid.Tile, signature: Int?)]
        let stop = Stop()
    }

    // Lets the painters of a batch that nobody needs any more give up.
    private final class Stop: @unchecked Sendable {
        private let lock = NSLock()
        private var value = false
        var called: Bool { lock.withLock { value } }
        func call() { lock.withLock { value = true } }
    }

    private static let reader = DispatchQueue(label: "Roadwright.flat.reader", qos: .userInitiated)
    private static let painter = DispatchQueue(label: "Roadwright.flat.painter", qos: .userInitiated, attributes: .concurrent)

    private(set) var scene: FlatScene?
    private(set) var life: FlatLife?
    var onScene: (() -> Void)?
    var onLife: (() -> Void)?

    // Held, not weak: the last map tells whether the next one is of the same
    // town, and the session drops it first.
    private var source: MapPaths?
    private var reading: FlatReading?
    private var busyReading = false
    private var state = 0

    private var camera = Camera(x: 0, y: 0, zoom: 1)
    private var screenScale: CGFloat = 1
    private var base, detail, previous: Sheet?
    private var whole: (grid: FlatGrid, area: CGRect)?
    private var batch: Batch?
    private var settled = true
    private var settle: Task<Void, Never>?
    private var lens: (grid: FlatGrid, state: Int, images: [FlatGrid.Tile: CGImage])?

    private var looking = false
    private var lookAgain: Task<Void, Never>?
    private var lastLook = 0.0

    init() {
        super.init(frame: .zero)
        isUserInteractionEnabled = false
        clipsToBounds = true
        backgroundColor = FlatMapView.grass
        NotificationCenter.default.addObserver(self, selector: #selector(dropSpare),
            name: UIApplication.didReceiveMemoryWarningNotification, object: nil)
    }

    required init?(coder: NSCoder) { nil }

    static let grass = UIColor(cgColor: FlatArt.shared.grounds["grass"]!.colour!)

    private var view: CGRect {
        CGRect(origin: camera.world(.zero, center: CGPoint(x: bounds.midX, y: bounds.midY)),
               size: CGSize(width: bounds.width / camera.zoom, height: bounds.height / camera.zoom))
    }

    func update(_ map: MapPaths?, camera: Camera, screenScale: CGFloat) {
        if self.screenScale != screenScale {
            clear()
            self.screenScale = screenScale
            whole = source?.flatBase(screenScale: screenScale)
        }
        if source !== map {
            // Another town has nothing in common with this one.
            if source?.game !== map?.game {
                clear()
                reading = nil
                scene = nil
                life = nil
            }
            source = map
            whole = map?.flatBase(screenScale: screenScale)
            read()
        }
        if self.camera != camera {
            self.camera = camera
            settled = false
            settle?.cancel()
            // Stretch what is there during a pinch. Paint once it rests.
            settle = Task { [weak self] in
                do { try await Task.sleep(for: .milliseconds(65)) } catch { return }
                self?.settled = true
                self?.next()
            }
        }
        place()
        next()
    }

    // MARK: Reading the town

    private func read() {
        guard !busyReading, let map = source, map.game != nil else { return }
        busyReading = true
        let last = reading
        Self.reader.async { [weak self] in
            let reading = FlatReading(map, after: last)
            let scene = reading.map { FlatScene(map, $0, art: .shared) }
            DispatchQueue.main.async {
                guard let self else { return }
                self.busyReading = false
                guard self.source === map else { return self.read() }
                guard let reading, let scene else {
                    // The town moved on. Its next map is on the way, unless
                    // the change was too small to need one.
                    DispatchQueue.main.asyncAfter(deadline: .now() + 0.3) { [weak self] in
                        if self?.source === map { self?.read() }
                    }
                    return
                }
                self.reading = reading
                self.scene = scene
                self.state += 1
                self.next()
                self.look()
                self.onScene?()
            }
        }
    }

    // Parked cars and people who wait change all the time, and a new bus stop
    // changes no road or building. Ask a few times each second.
    func look() {
        guard !looking, lookAgain == nil, let map = source, let game = map.game, let scene else { return }
        let wait = lastLook + 0.15 - CACurrentMediaTime()
        guard wait <= 0 else {
            lookAgain = Task { [weak self] in
                try? await Task.sleep(for: .seconds(wait))
                self?.lookAgain = nil
                self?.look()
            }
            return
        }
        lastLook = CACurrentMediaTime()
        looking = true
        let area = camera.zoom >= FlatLife.shownFrom ? view.insetBy(dx: -30, dy: -30) : nil
        Self.reader.async { [weak self] in
            let edits = game.sceneryVersion().edits
            let found = area.map {
                game.streetLife(left: Float($0.minX), top: Float($0.minY), right: Float($0.maxX), bottom: Float($0.maxY))
            }
            DispatchQueue.main.async {
                guard let self else { return }
                self.looking = false
                guard self.source === map else { return }
                if edits != scene.edits, self.scene === scene { self.read() }
                guard let found else { return }
                var life = self.life ?? FlatLife()
                life.update(found, scene: scene)
                self.life = life
                self.onLife?()
            }
        }
    }

    // MARK: Sheets

    private func clear() {
        batch?.stop.call()
        batch = nil
        for sheet in [base, detail, previous] { sheet?.layer.removeFromSuperlayer() }
        (base, detail, previous, lens) = (nil, nil, nil, nil)
    }

    @objc private func dropSpare() {
        previous?.layer.removeFromSuperlayer()
        (previous, lens) = (nil, nil)
        if let detail { trim(detail, margin: 0) }
    }

    private func trim(_ sheet: Sheet, margin: Int) {
        let keep = Set(sheet.grid.tiles(covering: view, margin: margin))
        for (tile, entry) in sheet.entries where !keep.contains(tile) {
            entry.layer.removeFromSuperlayer()
            sheet.entries[tile] = nil
        }
    }

    private func place() {
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        let origin = view.origin
        // On the pixels of the screen, a tile at its own scale stays sharp.
        func snap(_ value: CGFloat) -> CGFloat { (value * screenScale).rounded() / screenScale }
        for sheet in [base, previous, detail] {
            guard let sheet else { continue }
            let stretch = camera.zoom * screenScale / sheet.grid.scale
            sheet.layer.position = CGPoint(x: snap(-origin.x * camera.zoom), y: snap(-origin.y * camera.zoom))
            sheet.layer.setAffineTransform(CGAffineTransform(scaleX: stretch, y: stretch))
        }
        CATransaction.commit()
    }

    // MARK: Painting

    // One batch at a time, the one that the player needs most.
    private func next() {
        guard let scene, !bounds.isEmpty else { return }
        let wanted = FlatGrid(zoom: camera.zoom, scale: camera.zoom * screenScale)
        if let batch {
            // After a long pinch or jump, a batch may show none of the view.
            guard !batch.isBase, !batch.sheet.grid.serves(wanted) else { return }
            batch.stop.call()
            self.batch = nil
        }
        // A different scale starts a new sheet, at once if the old one is
        // short of the view or far from sharp.
        let seen = detail.map { $0.grid.tiles(covering: view) } ?? []
        let poor = detail.map { !$0.covers(seen) || !$0.grid.serves(wanted) } ?? true
        var target = detail
        if detail?.grid != wanted, settled || poor { target = Sheet(wanted, screenScale: screenScale) }
        if let target, start(target, target.grid.tiles(covering: view), scene) { return }
        if let (grid, area) = whole {
            let sheet = base.flatMap { $0.grid == grid ? $0 : nil } ?? Sheet(grid, screenScale: screenScale)
            if start(sheet, grid.tiles(covering: area), scene, isBase: true) { return }
        }
        guard settled, let detail else { return }
        trim(detail, margin: 2)
        _ = start(detail, detail.grid.tiles(covering: view, margin: 1), scene)
    }

    // False if every one of these tiles is up to date.
    private func start(_ sheet: Sheet, _ tiles: [FlatGrid.Tile], _ scene: FlatScene, isBase: Bool = false) -> Bool {
        let stale = tiles.filter { sheet.entries[$0]?.state != state }
        guard !stale.isEmpty else { return false }
        let batch = Batch(sheet: sheet, isBase: isBase, state: state, tiles: stale.map { ($0, sheet.entries[$0]?.signature) })
        self.batch = batch
        let grid = sheet.grid, work = batch.tiles, stop = batch.stop
        Self.painter.async { [weak self] in
            // Compare first: most edits change a tile or two.
            let results = UnsafeResults(count: work.count)
            DispatchQueue.concurrentPerform(iterations: work.count) { i in
                guard !stop.called else { return }
                let signature = scene.signature(grid.area(work[i].tile))
                results[i] = (signature == work[i].signature ? nil : grid.paint(work[i].tile, scene: scene), signature)
            }
            DispatchQueue.main.async { self?.finish(batch, results) }
        }
        return true
    }

    private func finish(_ batch: Batch, _ results: UnsafeResults) {
        guard !batch.stop.called else { return }
        self.batch = nil
        let sheet = batch.sheet, points = CGFloat(sheet.grid.side) / screenScale
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        for (i, (tile, _)) in batch.tiles.enumerated() {
            guard let (image, signature) = results[i] else { continue }
            if var entry = sheet.entries[tile] {
                if let image { entry.layer.contents = image }
                entry.signature = signature
                entry.state = batch.state
                sheet.entries[tile] = entry
            } else if let image {
                let layer = CALayer()
                layer.isOpaque = true
                layer.contentsScale = screenScale
                layer.frame = CGRect(x: CGFloat(tile.x) * points, y: CGFloat(tile.y) * points, width: points, height: points)
                layer.contents = image
                sheet.layer.addSublayer(layer)
                sheet.entries[tile] = Entry(layer: layer, signature: signature, state: batch.state)
            }
        }
        if sheet.layer.superlayer == nil {
            if batch.isBase {
                base?.layer.removeFromSuperlayer()
                base = sheet
                layer.insertSublayer(sheet.layer, at: 0)
            } else {
                previous?.layer.removeFromSuperlayer()
                previous = detail
                detail = sheet
                layer.addSublayer(sheet.layer)
            }
        }
        if let detail, detail.covers(detail.grid.tiles(covering: view)) {
            previous?.layer.removeFromSuperlayer()
            previous = nil
        }
        CATransaction.commit()
        place()
        next()
    }

    // MARK: Directions

    enum Directions { case all, at(CGPoint) }
    private var touched: (point: CGPoint, state: Int, road: UInt32?)?

    // The arrows on every lane of a highway. They come and go with the tools,
    // so they are not in the tiles.
    func directions(in ctx: CGContext, zoom: CGFloat, of shown: Directions) {
        guard let scene, zoom * screenScale > 0.8 else { return }
        var road: UInt32?
        switch shown {
        case .all: break
        case .at(let point):
            if touched?.point != point || touched?.state != state {
                touched = (point, state, source?.game?.highwayAt(x: Float(point.x), y: Float(point.y)))
            }
            guard let found = touched?.road else { return }
            road = found
        }
        let painter = FlatPainter(ctx, zoom: zoom, scale: zoom * screenScale)
        let box = FlatScene.box(ctx.boundingBoxOfClipPath)
        for entry in scene.directions where road == nil || entry.road == road {
            painter.arrows(entry.arrows.visible(box))
        }
    }

    // MARK: The magnifier

    // The lens needs its picture now. It moves with the finger over the same
    // few tiles, so keep them.
    func draw(in ctx: CGContext, zoom: CGFloat) {
        let area = ctx.boundingBoxOfClipPath
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setFillColor(Self.grass.cgColor)
        ctx.fill(area)
        guard let scene else { return }
        let grid = FlatGrid(zoom: zoom, scale: zoom * screenScale)
        if lens?.grid != grid || lens?.state != state || (lens?.images.count ?? 0) > 24 { lens = (grid, state, [:]) }
        ctx.interpolationQuality = .low
        for tile in grid.tiles(covering: area) {
            guard let image = lens?.images[tile] ?? grid.paint(tile, scene: scene) else { continue }
            lens?.images[tile] = image
            let box = grid.area(tile)
            ctx.saveGState()
            ctx.translateBy(x: box.minX, y: box.maxY)
            ctx.scaleBy(x: 1, y: -1)
            ctx.draw(image, in: CGRect(origin: .zero, size: box.size))
            ctx.restoreGState()
        }
    }
}

// Each painter writes only its own place, and all are done before the read.
private final class UnsafeResults: @unchecked Sendable {
    typealias Result = (image: CGImage?, signature: Int)
    private let slots: UnsafeMutableBufferPointer<Result?>

    init(count: Int) {
        slots = .allocate(capacity: count)
        slots.initialize(repeating: nil)
    }

    deinit {
        slots.deinitialize()
        slots.deallocate()
    }

    subscript(i: Int) -> Result? {
        get { slots[i] }
        set { slots[i] = newValue }
    }
}
