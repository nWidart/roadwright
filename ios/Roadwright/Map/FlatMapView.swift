import UIKit

// The ground of the flat map: everything but traffic, tools and labels.
// Other threads paint it into square pictures. Here they are only moved and
// stretched under the camera, so a pan costs the same over a town as over a
// field. FlatSheets says which pictures it takes.
@MainActor
final class FlatMapView: UIView {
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

    private var camera = Camera(x: 0, y: 0, zoom: 1)
    private var screenScale: CGFloat = 1
    private lazy var sheets = FlatSheets(root: layer, work: { work, then in
        Self.painter.async {
            work()
            DispatchQueue.main.async(execute: then)
        }
    }, later: { DispatchQueue.main.asyncAfter(deadline: .now() + $0, execute: $1) })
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

    // The first frame needs it, before a thread of its own reads the art.
    static let grass = UIColor(cgColor: FlatArt.grass)

    private var view: CGRect {
        CGRect(origin: camera.world(.zero, center: CGPoint(x: bounds.midX, y: bounds.midY)),
               size: CGSize(width: bounds.width / camera.zoom, height: bounds.height / camera.zoom))
    }

    func update(_ map: MapPaths?, camera: Camera, screenScale: CGFloat) {
        if source !== map || self.screenScale != screenScale {
            // Another town has nothing in common with this one.
            if source?.game !== map?.game {
                sheets.reset()
                reading = nil
                scene = nil
                life = nil
                lens = nil
            }
            let changed = source !== map
            source = map
            self.screenScale = screenScale
            sheets.cover(map?.flatBase(screenScale: screenScale))
            if changed { read() }
        }
        self.camera = camera
        sheets.move(to: view, zoom: camera.zoom, screenScale: screenScale)
    }

    // True while another map covers the whole screen. That one takes a moment
    // to slide in.
    var covered = false {
        didSet {
            guard covered != oldValue else { return }
            guard covered else { return sheets.awake = true }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.7) { [weak self] in
                guard let self, covered else { return }
                sheets.awake = false
                dropLens()
            }
        }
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
                self.sheets.show(scene)
                self.look()
                self.findHighway()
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
        // People at a stop show from farther away than a parked car.
        let area = camera.zoom >= min(FlatLife.shownFrom, FlatArt.shared.shelter.shownFrom) ? view.insetBy(dx: -30, dy: -30) : nil
        Self.reader.async { [weak self] in
            let found = area.map {
                game.streetLife(left: Float($0.minX), top: Float($0.minY), right: Float($0.maxX), bottom: Float($0.maxY))
            }
            // Asked last: if it is that of the scene, so was the look.
            let edits = game.sceneryVersion().edits
            DispatchQueue.main.async {
                guard let self else { return }
                self.looking = false
                guard self.source === map else { return }
                if edits != scene.edits, self.scene === scene { self.read() }
                guard let found else { return }
                var life = self.life ?? FlatLife()
                guard life.update(found, scene: scene, edits: edits) else { return }
                self.life = life
                self.onLife?()
            }
        }
    }

    @objc private func dropSpare() {
        sheets.dropSpare()
        dropLens()
    }

    func dropLens() { lens = nil }

    // MARK: Directions

    private var tapped: (point: CGPoint, road: UInt32?)?

    // The place that the player tapped, if there is a road.
    func tap(_ point: CGPoint?) {
        guard tapped?.point != point else { return }
        let shown = tapped?.road != nil
        tapped = point.map { ($0, nil) }
        if shown { onScene?() }
        findHighway()
    }

    // The answer can wait for a step of the town.
    private func findHighway() {
        guard let point = tapped?.point, let game = source?.game else { return }
        Self.reader.async { [weak self] in
            let road = game.highwayAt(x: Float(point.x), y: Float(point.y))
            DispatchQueue.main.async {
                guard let self, self.tapped?.point == point, self.tapped?.road != road else { return }
                self.tapped?.road = road
                self.onScene?()
            }
        }
    }

    // The arrows on every lane of all highways, or of the tapped one. They
    // come and go with the tools, so they are not in the tiles.
    func directions(in ctx: CGContext, zoom: CGFloat, all: Bool) {
        guard let scene, zoom * screenScale > 0.8, all || tapped?.road != nil else { return }
        FlatPainter(ctx, zoom: zoom, scale: zoom * screenScale).directions(scene, of: all ? nil : tapped?.road)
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
        if lens?.grid != grid || lens?.state != sheets.state || (lens?.images.count ?? 0) > 12 { lens = (grid, sheets.state, [:]) }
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
