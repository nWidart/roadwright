import QuartzCore

// What the tiles show: a FlatScene in the game. None of it changes, so any
// thread may ask.
protocol FlatPicture: AnyObject, Sendable {
    // The same number means that the tile looks the same.
    func signature(_ area: CGRect) -> Int
    func paint(_ tile: FlatGrid.Tile, of grid: FlatGrid) -> CGImage?
}

extension FlatScene: FlatPicture {
    func paint(_ tile: FlatGrid.Tile, of grid: FlatGrid) -> CGImage? { grid.paint(tile, scene: self) }
}

// Three sheets of tiles lie on top of each other. The base covers the whole
// town at one modest sharpness. The detail has the exact sharpness of the
// camera, for the view and one tile around it. While a new detail is on its
// way, the last one stays.
@MainActor
final class FlatSheets {
    typealias Then = @MainActor @Sendable () -> Void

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

    private let root: CALayer
    // Does the first part on other threads, then the second here.
    private let work: (@escaping @Sendable () -> Void, @escaping Then) -> Void
    private let later: (Double, @escaping Then) -> Void

    private(set) var state = 0
    private var scene: (any FlatPicture)?
    private var whole: (grid: FlatGrid, area: CGRect)?
    private var view = CGRect.null
    private var zoom: CGFloat = 1
    private var screenScale: CGFloat = 1
    private var base, detail, previous: Sheet?
    private var batch: Batch?
    private var settled = true
    private var moves = 0

    init(root: CALayer, work: @escaping (@escaping @Sendable () -> Void, @escaping Then) -> Void,
         later: @escaping (Double, @escaping Then) -> Void) {
        self.root = root
        self.work = work
        self.later = later
    }

    // For the checks: the tiles of each sheet and how sharp the detail is.
    var held: (base: Set<FlatGrid.Tile>, detail: Set<FlatGrid.Tile>, previous: Set<FlatGrid.Tile>) {
        func tiles(_ sheet: Sheet?) -> Set<FlatGrid.Tile> { sheet.map { Set($0.entries.keys) } ?? [] }
        return (tiles(base), tiles(detail), tiles(previous))
    }
    var sharpness: CGFloat? { detail?.grid.scale }

    func contents(_ tile: FlatGrid.Tile) -> Any? { detail?.entries[tile]?.layer.contents }

    // MARK: What to show

    func cover(_ whole: (grid: FlatGrid, area: CGRect)?) { self.whole = whole }

    func show(_ scene: any FlatPicture) {
        self.scene = scene
        state += 1
        next()
    }

    func move(to view: CGRect, zoom: CGFloat, screenScale: CGFloat) {
        if self.screenScale != screenScale {
            clear()
            self.screenScale = screenScale
        }
        if self.view != view || self.zoom != zoom {
            (self.view, self.zoom) = (view, zoom)
            settled = false
            moves += 1
            // Stretch what is there during a pinch. Paint once it rests.
            later(0.065) { [weak self, moves] in
                guard let self, self.moves == moves else { return }
                settled = true
                next()
            }
        }
        place()
        next()
    }

    func reset() {
        clear()
        scene = nil
    }

    private func clear() {
        batch?.stop.call()
        batch = nil
        for sheet in [base, detail, previous] { sheet?.layer.removeFromSuperlayer() }
        (base, detail, previous) = (nil, nil, nil)
    }

    func dropSpare() {
        previous?.layer.removeFromSuperlayer()
        previous = nil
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
            let stretch = zoom * screenScale / sheet.grid.scale
            sheet.layer.position = CGPoint(x: snap(-origin.x * zoom), y: snap(-origin.y * zoom))
            sheet.layer.setAffineTransform(CGAffineTransform(scaleX: stretch, y: stretch))
        }
        CATransaction.commit()
    }

    // MARK: Painting

    // One batch at a time, the one that the player needs most.
    private func next() {
        guard let scene, !view.isEmpty else { return }
        let wanted = FlatGrid(zoom: zoom, scale: zoom * screenScale)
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
    private func start(_ sheet: Sheet, _ tiles: [FlatGrid.Tile], _ scene: any FlatPicture, isBase: Bool = false) -> Bool {
        let stale = tiles.filter { sheet.entries[$0]?.state != state }
        guard !stale.isEmpty else { return false }
        let batch = Batch(sheet: sheet, isBase: isBase, state: state, tiles: stale.map { ($0, sheet.entries[$0]?.signature) })
        self.batch = batch
        let grid = sheet.grid, tiles = batch.tiles, stop = batch.stop
        let results = UnsafeResults(count: tiles.count)
        work({
            // Compare first: most edits change a tile or two.
            DispatchQueue.concurrentPerform(iterations: tiles.count) { i in
                guard !stop.called else { return }
                let signature = scene.signature(grid.area(tiles[i].tile))
                results[i] = (signature == tiles[i].signature ? nil : scene.paint(tiles[i].tile, of: grid), signature)
            }
        }, { [weak self] in self?.finish(batch, results) })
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
                root.insertSublayer(sheet.layer, at: 0)
            } else {
                previous?.layer.removeFromSuperlayer()
                previous = detail
                detail = sheet
                root.addSublayer(sheet.layer)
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
