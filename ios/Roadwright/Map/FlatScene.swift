import CoreGraphics
import Foundation

// Everything on the flat map but its traffic, for one state of the town.
// The scene is built away from the main thread and never changes, so several
// threads can paint parts of it at once. FlatPainter lays it down.
final class FlatScene: @unchecked Sendable {
    // Bounds as minX, minY, -maxX, -maxY: one comparison tells if two meet.
    typealias Box = SIMD4<Float>

    static func box(_ rect: CGRect) -> Box {
        Box(Float(rect.minX), Float(rect.minY), -Float(rect.maxX), -Float(rect.maxY))
    }

    static func rect(_ box: Box) -> CGRect {
        CGRect(x: CGFloat(box.x), y: CGFloat(box.y), width: CGFloat(-box.z - box.x), height: CGFloat(-box.w - box.y))
    }

    // Many things of one kind. The marks tell whether what a tile shows of
    // them is still the same after an edit, without painting it again.
    struct Pile<Item> {
        private(set) var items: [Item] = []
        private var boxes: [Box] = []
        private var marks: [Int] = []
        var isEmpty: Bool { items.isEmpty }

        mutating func add(_ item: Item, _ box: CGRect, mark: Int) {
            items.append(item)
            boxes.append(FlatScene.box(box))
            marks.append(mark)
        }

        func indices(in view: Box) -> [Int] {
            let far = Box(-view.z, -view.w, -view.x, -view.y)
            return boxes.indices.filter { Swift.all(boxes[$0] .<= far) }
        }

        func visible(_ view: Box) -> [Item] { indices(in: view).map { items[$0] } }

        // Those that meet some of the places, and the places they meet.
        func touching(_ places: [Box]) -> (items: [Item], places: [Box]) {
            guard let first = places.first else { return ([], []) }
            var met = Array(repeating: false, count: places.count), found: [Item] = []
            for i in indices(in: places.reduce(first) { pointwiseMin($0, $1) }) {
                let box = boxes[i], far = Box(-box.z, -box.w, -box.x, -box.y)
                var any = false
                for (k, place) in places.enumerated() where Swift.all(place .<= far) { (any, met[k]) = (true, true) }
                if any { found.append(items[i]) }
            }
            return (found, zip(places, met).filter(\.1).map(\.0))
        }

        var all: [(item: Item, box: CGRect)] {
            zip(items, boxes).map { ($0, FlatScene.rect($1)) }
        }

        func sign(_ view: Box, into hasher: inout Hasher) {
            for i in indices(in: view) { hasher.combine(marks[i]) }
            hasher.combine(-1)
        }
    }

    // One of the coats that Rust made, as shapes that a tile can pick from.
    struct Coat {
        let coat: FlatCoatStyle
        var shapes = Pile<Range<Int>>()
        let floats: [Float]
    }

    struct Strip {
        let path: CGPath
        let width: CGFloat
        let start, end: CGColor
        let from, to: CGPoint
        var blended: Bool { start != end }
    }

    struct Patch {
        let path: CGPath
        // The disc at the middle of a junction, without its kerb.
        let middle: CGPoint
        let radius: CGFloat
        let colour: CGColor
        // A straight join has no area.
        let empty: Bool
    }

    struct Line {
        let kind: Int
        let light: Bool
        let path: CGPath
    }

    struct Lot {
        let place: CGAffineTransform
        let look: FlatLot.Look
        let light: LotLook
        let facing: CGFloat
    }

    struct Tree {
        let at: CGPoint
        let radius: CGFloat
        let kind: Int
        let turn: CGFloat
    }

    struct Arrow {
        let path: CGPath
        let light: Bool
    }

    struct Deck {
        let level: Int
        // Outlines that do not overlap, so that it is no darker where two
        // shadows fall.
        let shadow: Pile<CGPath>
        let shadowColour: CGColor
        let coats: [Coat]
        let pillars: [Coat]
        let surfaces: Pile<Strip>
        let joins: [Coat]
        let lines: Pile<Line>
        let arrows: Pile<Arrow>
        // Where this deck hides the vehicles below it. The foot of a ramp
        // has none under it, only the tail of a car that has just come down.
        let cover: Pile<Cover>
    }

    // A road by its line, or a join by its outline: the roads that meet
    // stop at the edge of it.
    struct Cover {
        let path: CGPath
        let width: CGFloat
        let filled: Bool
    }

    let country, roadside: [Coat]
    let lots: Pile<Lot>
    // In the order to paint them: a taper lies under the road it joins, and a
    // faster road over a slower one.
    let layers: [(strips: Pile<Strip>, patches: Pile<Patch>)]
    let lines: Pile<Line>
    let arrows: Pile<Arrow>
    let trees: Pile<Tree>
    let decks: [Deck]
    let shelters: [BusShelter]
    let shelterPlaces: Pile<CGAffineTransform>
    let directions: [(road: UInt32, level: Int, arrows: Pile<Arrow>)]
    let locked: Bool
    let unlocked: [CGRect]
    let closedPlots: [Plot]
    let parking: [ParkingLot]
    let edits: UInt32

    init(_ map: MapPaths, _ reading: FlatReading, art: FlatArt) {
        let town = map.snapshot
        country = reading.country
        roadside = reading.roadside
        edits = reading.details.revision
        locked = town.tiles[0] == 1
        unlocked = map.unlocked

        var lots = Pile<Lot>()
        var parking: [ParkingLot] = []
        for (i, entry) in map.lots.enumerated() {
            var plot = entry.plot
            if reading.designs.indices.contains(i) { plot.design = reading.designs[i] }
            let lot = Lot(plot, art: art)
            var hasher = Hasher()
            for value in [plot.x, plot.y, plot.facing, plot.width, plot.depth] { hasher.combine(value) }
            hasher.combine(plot.design)
            hasher.combine(plot.model)
            // Room for the shadow and the end of the drive.
            lots.add(lot, entry.bounds.insetBy(dx: -4, dy: -4), mark: hasher.finalize())
            if reading.details.parkingPlots.indices.contains(i), !lot.look.bays.isEmpty {
                parking.append(lot.parking(plot: reading.details.parkingPlots[i]))
            }
        }
        self.lots = lots
        self.parking = parking
        closedPlots = reading.closed.compactMap { map.lots.indices.contains(Int($0)) ? map.lots[Int($0)].plot : nil }

        layers = Self.pavement(town, ends: Set(map.ends), art: art)
        lines = Self.lines(town.markings, art: art)

        let (arrows, raised) = Self.arrows(reading.details.arrows)
        self.arrows = arrows
        directions = reading.details.directions.flatMap { road in
            let (ground, raised) = Self.arrows(road.arrows)
            return [(road.road, 0, ground)] + raised.map { (road.road, $0, $1) }
        }
        var trees = Pile<Tree>()
        reading.trees.eachRow(5) { row in
            let tree = Tree(at: CGPoint(x: CGFloat(row[0]), y: CGFloat(row[1])), radius: CGFloat(row[2]),
                            kind: Int(row[3]), turn: CGFloat(row[4]))
            // The shadow is the farthest: half a radius away.
            let reach = 1.6 * tree.radius
            trees.add(tree, CGRect(around: tree.at, reach), mark: Self.mark(row))
        }
        self.trees = trees
        decks = reading.decks.map { Deck($0, arrows: raised[Int($0.level)] ?? Pile(), art: art) }

        shelters = reading.details.shelters
        var places = Pile<CGAffineTransform>()
        for stop in shelters {
            let place = Self.place(stop)
            let box = CGRect(around: CGPoint(x: place.tx, y: place.ty), 20)
            places.add(place, box, mark: Self.mark([stop.kerbX, stop.kerbY, stop.alongX, stop.alongY][...]))
        }
        shelterPlaces = places
    }

    static func place(_ stop: BusShelter) -> CGAffineTransform {
        CGAffineTransform(a: CGFloat(stop.alongX), b: CGFloat(stop.alongY), c: -CGFloat(stop.alongY),
                          d: CGFloat(stop.alongX), tx: CGFloat(stop.kerbX), ty: CGFloat(stop.kerbY))
    }

    static func mark(_ values: ArraySlice<Float>) -> Int {
        var hasher = Hasher()
        values.withUnsafeBytes { hasher.combine(bytes: $0) }
        return hasher.finalize()
    }

    // The same number for two scenes means the same picture of this area.
    func signature(_ area: CGRect) -> Int {
        let view = Self.box(area)
        var hasher = Hasher()
        for coat in country + roadside { coat.shapes.sign(view, into: &hasher) }
        lots.sign(view, into: &hasher)
        for (strips, patches) in layers {
            strips.sign(view, into: &hasher)
            patches.sign(view, into: &hasher)
        }
        lines.sign(view, into: &hasher)
        arrows.sign(view, into: &hasher)
        trees.sign(view, into: &hasher)
        for deck in decks {
            deck.shadow.sign(view, into: &hasher)
            for coat in deck.coats + deck.joins { coat.shapes.sign(view, into: &hasher) }
            deck.surfaces.sign(view, into: &hasher)
            deck.lines.sign(view, into: &hasher)
            deck.arrows.sign(view, into: &hasher)
        }
        shelterPlaces.sign(view, into: &hasher)
        if locked {
            for tile in unlocked {
                let part = tile.intersection(area)
                if !part.isEmpty { for v in [part.minX, part.minY, part.width, part.height] { hasher.combine(v) } }
            }
        }
        return hasher.finalize()
    }

    private static func pavement(_ map: TownMap, ends: Set<MapPaths.End>, art: FlatArt)
        -> [(strips: Pile<Strip>, patches: Pile<Patch>)]
    {
        var layers = Array(repeating: (strips: Pile<Strip>(), patches: Pile<Patch>()), count: art.surfaces.count + 1)
        let twoLanes = 2 * CGFloat(map.laneWidth)
        let deadEnds = Set(ends.map { SIMD2($0.x, $0.y) })
        // A wider outline shows when the camera is far away.
        let edge = art.farKerb.width
        map.surfaces.eachLine(3) { head, points in
            let width = CGFloat(head[1])
            let line = Array(points)
            // Only a dead end stops where it says.
            let closed = (deadEnds.contains(SIMD2(line[0], line[1])), deadEnds.contains(SIMD2(line[line.count - 2], line[line.count - 1])))
            let path = line.lapped(0..<line.count, start: closed.0 ? 0 : 0.2, end: closed.1 ? 0 : 0.2)
            let strip = Strip(path: path, width: width, start: art.surface(head[0]).colour,
                              end: art.surface(head[2]).colour, from: points.first2, to: points.last2)
            let r = width / 2 + edge
            layers[strip.blended || width < twoLanes ? 0 : 1 + art.surfaceIndex(head[0])].strips
                .add(strip, path.boundingBoxOfPath.insetBy(dx: -r, dy: -r),
                     mark: (mark(head) &* 31 &+ mark(points)) &* 4 &+ (closed.0 ? 1 : 0) &+ (closed.1 ? 2 : 0))
        }
        map.patches.eachLine(4) { head, points in
            let middle = CGPoint(x: CGFloat(head[2]), y: CGFloat(head[3]))
            let radius = CGFloat(head[0])
            let path = points.outlinePath
            let patch = Patch(path: path, middle: middle, radius: radius, colour: art.surface(head[1]).colour, empty: points.count == 4)
            let r = radius + edge
            let box = path.boundingBoxOfPath.union(CGRect(origin: middle, size: .zero)).insetBy(dx: -r, dy: -r)
            layers[1 + art.surfaceIndex(head[1])].patches.add(patch, box, mark: mark(head) &* 31 &+ mark(points))
        }
        return layers
    }

    // How far each piece of a ramp reaches past its ends, over what is there.
    static let overRamp: CGFloat = 0.4

    // The lines of a ramp are cut in `pieces` where it changes colour. Longer
    // ones hide that, but would move the dashes of a broken line.
    static func lines(_ rows: [Float], art: FlatArt, pieces: Bool = false) -> Pile<Line> {
        let solid = pieces ? Set(art.markings.filter { $0.dash.isEmpty && $0.cap == .butt }.map(\.kind)) : []
        var lines = Pile<Line>()
        rows.eachLine(2) { head, points in
            let path = solid.contains(Int(head[0])) ? Array(points).lapped(0..<points.count, by: overRamp) : points.linePath
            // The shade of a hard shoulder is as wide as a lane.
            let r: CGFloat = head[0] == 5 ? 2 : 0.5
            lines.add(Line(kind: Int(head[0]), light: art.surface(head[1]).light, path: path),
                      path.boundingBoxOfPath.insetBy(dx: -r, dy: -r), mark: mark(head) &* 31 &+ mark(points))
        }
        return lines
    }

    // Those on the ground, then those on each deck.
    private static func arrows(_ rows: [Float]) -> (Pile<Arrow>, [Int: Pile<Arrow>]) {
        var levels: [Int: Pile<Arrow>] = [:]
        var i = 0
        while i + 2 < rows.count {
            let count = Int(rows[i]), last = i + 3 + 3 * count
            guard last <= rows.count else { break }
            let path = CGMutablePath()
            for k in 0..<count {
                let p = rows.point(i + 3 + 3 * k)
                if k == 0 { path.move(to: p) } else { path.addLine(to: p) }
            }
            path.closeSubpath()
            levels[Int(rows[i + 2]), default: Pile()].add(
                Arrow(path: path, light: rows[i + 1] == 1), path.boundingBoxOfPath, mark: mark(rows[i..<last]))
            i = last
        }
        return (levels.removeValue(forKey: 0) ?? Pile(), levels)
    }
}

extension FlatScene.Lot {
    init(_ plot: Plot, art: FlatArt) {
        let (lot, scale) = art.lot(model: Int(plot.model), width: CGFloat(plot.width), depth: CGFloat(plot.depth))
        light = lotLook(design: plot.design, facing: plot.facing)
        look = lot.look(light)
        // The art faces down, and a facing of zero points right.
        facing = CGFloat(plot.facing) - .pi / 2
        place = CGAffineTransform(translationX: CGFloat(plot.x), y: CGFloat(plot.y))
            .rotated(by: facing).scaledBy(x: scale.width, y: scale.height)
    }

    // The bays, on the map.
    func parking(plot: UInt32) -> ParkingLot {
        ParkingLot(plot: plot, heading: Float(look.heading + facing),
            bays: look.bays.flatMap { bay in
                let bay = bay.applying(place)
                return [Float(bay.x), Float(bay.y)]
            },
            loading: look.loading.map {
                let bay = $0.applying(place)
                return LoadingBay(x: Float(bay.x), y: Float(bay.y), heading: Float(look.loadingHeading + facing))
            })
    }
}

private extension FlatScene.Deck {
    private static func outlines(_ coats: [FlatScene.Coat]) -> FlatScene.Pile<CGPath> {
        var all = FlatScene.Pile<CGPath>()
        for coat in coats {
            for (range, box) in coat.shapes.all {
                var shape: CGPath
                switch coat.coat.kind {
                case .line:
                    shape = coat.floats.lapped((range.lowerBound + 1)..<range.upperBound)
                        .copy(strokingWithWidth: coat.coat.width, lineCap: .butt, lineJoin: .round, miterLimit: 1)
                case .dots: shape = CGPath(ellipseIn: box, transform: nil)
                default: shape = coat.floats[(range.lowerBound + 1)..<range.upperBound].linePath
                }
                shape = shape.normalized(using: .winding)
                for other in all.visible(FlatScene.box(box)) { shape = shape.subtracting(other) }
                all.add(shape, box, mark: FlatScene.mark(coat.floats[range]) ^ coat.coat.width.hashValue)
            }
        }
        return all
    }

    init(_ deck: RaisedDeck, arrows: FlatScene.Pile<FlatScene.Arrow>, art: FlatArt) {
        level = Int(deck.level)
        shadow = Self.outlines(deck.shadow.map(FlatScene.Coat.init))
        shadowColour = FlatArt.colour(Int(deck.shadow.first?.colour ?? 0), alpha: CGFloat(deck.shadowAlpha))
        coats = deck.coats.map(FlatScene.Coat.init)
        // The only coats of a deck with round ends.
        pillars = coats.filter(\.coat.roundEnds)
        joins = deck.joins.map(FlatScene.Coat.init)
        lines = FlatScene.lines(deck.lines, art: art, pieces: true)
        self.arrows = arrows
        var surfaces = FlatScene.Pile<FlatScene.Strip>()
        var cover = FlatScene.Pile<FlatScene.Cover>()
        // The deck and its kerb on both sides.
        let edges: CGFloat = 3.5
        deck.surfaces.eachLine(8) { head, points in
            let head = Array(head)
            // The pieces of a ramp change colour where they meet. Reach past
            // the edge below, which would show as a line across the foot.
            let path = Array(points).lapped(0..<points.count, by: FlatScene.overRamp)
            let strip = FlatScene.Strip(path: path, width: CGFloat(head[0]), start: FlatArt.colour(Int(head[1])),
                end: FlatArt.colour(Int(head[2])), from: head.point(4), to: head.point(6))
            let r = strip.width / 2 + 2
            let box = path.boundingBoxOfPath.insetBy(dx: -r, dy: -r)
            surfaces.add(strip, box, mark: FlatScene.mark(head[...]) &* 31 &+ FlatScene.mark(points))
            if head[3] >= Float(deck.level) - 0.6 { cover.add(FlatScene.Cover(path: path, width: strip.width + edges, filled: false), box, mark: 0) }
        }
        for join in joins {
            for (range, box) in join.shapes.all {
                let path = join.coat.kind == .dots ? CGPath(ellipseIn: box, transform: nil)
                    : join.floats[(range.lowerBound + 1)..<range.upperBound].outlinePath
                cover.add(FlatScene.Cover(path: path, width: edges, filled: true), box.insetBy(dx: -edges, dy: -edges), mark: 0)
            }
        }
        self.surfaces = surfaces
        self.cover = cover
    }
}

// How to lay a coat, without its shapes.
struct FlatCoatStyle {
    let kind: CoatKind
    let colour: CGColor?
    let texture: String?
    let angle, alpha, width: CGFloat
    let roundEnds: Bool
}

extension FlatScene.Coat {
    init(_ coat: Coat) {
        self.coat = FlatCoatStyle(kind: coat.kind, colour: coat.colour.map { FlatArt.colour(Int($0)) },
            texture: coat.texture.map { $0 == .field ? "field" : "water" }, angle: CGFloat(coat.angle),
            alpha: CGFloat(coat.alpha), width: CGFloat(coat.width), roundEnds: coat.roundEnds)
        floats = coat.shapes
        // Two coats can have the same shapes in other colours.
        var hasher = Hasher()
        hasher.combine(coat.colour)
        hasher.combine(coat.width)
        let style = hasher.finalize()
        var i = 0
        while i < floats.count {
            let next: Int
            var box: CGRect
            switch coat.kind {
            case .fill, .line:
                next = i + 1 + 2 * Int(floats[i])
                guard next <= floats.count, next > i + 1 else { return }
                box = floats[(i + 1)..<next].bounds
                if coat.kind == .line { box = box.insetBy(dx: -self.coat.width / 2, dy: -self.coat.width / 2) }
            case .dots:
                next = i + 3
                guard next <= floats.count else { return }
                let r = CGFloat(floats[i + 2])
                box = CGRect(around: floats.point(i), r)
            case .triangles:
                next = i + 7
                guard next <= floats.count else { return }
                box = floats[(i + 1)..<next].bounds.insetBy(dx: -0.5, dy: -0.5)
            }
            shapes.add(i..<next, box, mark: FlatScene.mark(floats[i..<next]) ^ style)
            i = next
        }
    }
}

// What the bridge gives for one state of the town.
struct FlatReading {
    var country: [FlatScene.Coat] = []
    var roadside: [FlatScene.Coat] = []
    var decks: [RaisedDeck] = []
    var trees: [Float] = []
    var details: MapDetails
    var designs: [Int32] = []
    var closed: [UInt32] = []
    var roads: UInt32 = 0

    // Fields and water never change, and verges only with the roads. Keep
    // those of the last reading. A result is nil when the town moved on
    // while reading: the session then has a newer map on its way. A picture
    // from far away can do without the roadside.
    init?(_ map: MapPaths, after last: FlatReading?, roadside wanted: Bool = true) {
        guard let game = map.game else { return nil }
        let now = game.sceneryVersion()
        guard now.roads == map.version.roads, now.buildings == map.version.buildings else { return nil }
        details = game.mapDetails()
        let trees = game.standingTrees()
        self.trees = trees.trees
        designs = game.designs()
        closed = game.closedBuildings()
        country = last?.country ?? game.country().map(FlatScene.Coat.init)
        if let last, last.roads == now.roads {
            roadside = last.roadside
            decks = last.decks
        } else {
            let raised = game.raisedDecks()
            guard raised.roads == now.roads else { return nil }
            if wanted {
                let side = game.roadside()
                guard side.roads == now.roads else { return nil }
                roadside = side.coats.map(FlatScene.Coat.init)
            }
            decks = raised.decks
        }
        roads = now.roads
        let end = game.sceneryVersion()
        guard end.roads == now.roads, end.buildings == now.buildings, details.buildings == now.buildings else { return nil }
    }
}

extension CGRect {
    init(around middle: CGPoint, _ reach: CGFloat) {
        self.init(x: middle.x - reach, y: middle.y - reach, width: 2 * reach, height: 2 * reach)
    }
}

extension Array where Element == Float {
    // Rows that give the number of points, `extra` more values, then x, y pairs.
    func eachLine(_ extra: Int, _ visit: (_ head: ArraySlice<Float>, _ points: ArraySlice<Float>) -> Void) {
        var i = 0
        while i < count {
            let from = i + 1 + extra
            let to = from + 2 * Int(self[i])
            guard to <= count, to >= from + 2 else { return }
            // Slices keep the indices of the whole list, so give each its own.
            visit(ArraySlice(Array(self[(i + 1)..<from])), self[from..<to])
            i = to
        }
    }

    // Two square ends that only touch show a hairline of what is below. Take
    // such a line a little past its ends.
    func lapped(_ range: Range<Int>, by lap: CGFloat = 0.2) -> CGPath { lapped(range, start: lap, end: lap) }

    func lapped(_ range: Range<Int>, start: CGFloat, end: CGFloat) -> CGPath {
        let path = CGMutablePath()
        func beyond(_ i: Int, _ next: Int, _ lap: CGFloat) -> CGPoint {
            let p = point(i), q = point(next)
            let length = Swift.max(0.001, hypot(p.x - q.x, p.y - q.y))
            return CGPoint(x: p.x + lap * (p.x - q.x) / length, y: p.y + lap * (p.y - q.y) / length)
        }
        let first = range.lowerBound, last = range.upperBound - 2
        guard last > first else { return path }
        path.move(to: beyond(first, first + 2, start))
        for i in stride(from: first + 2, to: last, by: 2) { path.addLine(to: point(i)) }
        path.addLine(to: beyond(last, last - 2, end))
        return path
    }

    func eachRow(_ size: Int, _ visit: (ArraySlice<Float>) -> Void) {
        for i in stride(from: 0, through: count - size, by: size) { visit(ArraySlice(Array(self[i..<(i + size)]))) }
    }
}

extension ArraySlice where Element == Float {
    private func point(_ i: Int) -> CGPoint { CGPoint(x: CGFloat(self[i]), y: CGFloat(self[i + 1])) }
    var first2: CGPoint { point(startIndex) }
    var last2: CGPoint { point(endIndex - 2) }

    var linePath: CGPath {
        let path = CGMutablePath()
        for i in stride(from: startIndex, to: endIndex, by: 2) {
            if i == startIndex { path.move(to: point(i)) } else { path.addLine(to: point(i)) }
        }
        return path
    }

    // The same, closed.
    var outlinePath: CGPath {
        let path = CGMutablePath()
        path.addPath(linePath)
        path.closeSubpath()
        return path
    }

    var bounds: CGRect {
        var low = SIMD2<Float>(repeating: .infinity), high = -low
        for i in stride(from: startIndex, to: endIndex - 1, by: 2) {
            let p = SIMD2(self[i], self[i + 1])
            low = pointwiseMin(low, p)
            high = pointwiseMax(high, p)
        }
        return CGRect(x: CGFloat(low.x), y: CGFloat(low.y), width: CGFloat(high.x - low.x), height: CGFloat(high.y - low.y))
    }
}
