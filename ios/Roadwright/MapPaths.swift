import CoreGraphics
import Foundation

extension Camera {
    func world(_ point: CGPoint, center: CGPoint) -> CGPoint {
        CGPoint(x: x + (point.x - center.x) / zoom, y: y + (point.y - center.y) / zoom)
    }

    func zoomed(by scale: CGFloat, at point: CGPoint, center: CGPoint) -> Camera {
        let anchor = world(point, center: center)
        let next = min(8, max(0.03, zoom * scale))
        return Camera(
            x: anchor.x - (point.x - center.x) / next,
            y: anchor.y - (point.y - center.y) / next, zoom: next)
    }
}

// Decode the Rust snapshot once per map change. Moving vehicles arrive separately.
// Paths are built once and never mutated after init. CGPath has no
// Sendable conformance, but the overview worker only reads it.
final class MapPaths: @unchecked Sendable {
    static func lotScale(_ pixelsPerMetre: CGFloat) -> Int? {
        [1, 3, 6].first { CGFloat($0) >= pixelsPerMetre }
    }

    struct Deck {
        var roads: [Int] = []
        var markings: [Int] = []
        var arrows: [Int] = []
    }
    private(set) var decks = Array(repeating: Deck(), count: 3)
    let snapshot: TownMap
    let townPins: [TownPin]
    let lots: [(plot: Plot, bounds: CGRect)]
    private(set) var terrain: [(kind: Int, width: CGFloat, path: CGPath)] = []
    private(set) var roads: [(speed: Float, width: CGFloat, path: CGPath, bounds: CGRect)] = []
    private(set) var markings: [(kind: Int, speed: Float, path: CGPath, bounds: CGRect)] = []
    private(set) var directions: [RoadArrow] = []

    init(_ map: TownMap) {
        self.snapshot = map
        townPins = (try? JSONDecoder().decode([TownPin].self, from: Data(map.townPins.utf8))) ?? []
        let buildings = map.buildings
        lots = stride(from: 0, to: buildings.count, by: 6).map { i in
            let plot = Plot(
                x: buildings[i], y: buildings[i + 1], facing: buildings[i + 2],
                width: buildings[i + 4], depth: buildings[i + 5], model: UInt32(buildings[i + 3]))
            // The art extends one metre beyond each side. Include all
            // corners even when the building faces a diagonal street.
            let r = hypot(CGFloat(plot.width) + 2, CGFloat(plot.depth) + 2) / 2
            return (plot, CGRect(origin: buildings.point(i), size: .zero).insetBy(dx: -r, dy: -r))
        }
        let land = map.terrain
        var i = 0
        while i < land.count {
            let count = Int(land[i + 2])
            terrain.append((Int(land[i]), CGFloat(land[i + 1]), land.path(i + 3, count)))
            i += 3 + count * 2
        }
        // Fertile soil can overlap a river. Draw the water over it.
        terrain.sort { ($0.kind == 3 ? -1 : $0.kind) < ($1.kind == 3 ? -1 : $1.kind) }
        let streets = map.roads
        i = 0
        while i < streets.count {
            let count = Int(streets[i])
            let index = 2 * roads.count
            let deck = Int(max(map.levels[index], map.levels[index + 1]))
            decks[deck].roads.append(roads.count)
            if map.oneWay[roads.count],
                let arrow = RoadArrow(streets, offset: i + 3, count: count)
            {
                decks[deck].arrows.append(directions.count)
                directions.append(arrow)
            }
            let path = streets.path(i + 3, count)
            let width = CGFloat(streets[i + 2])
            let radius = (width + 3) / 2
            roads.append((streets[i + 1], width, path, path.boundingBox.insetBy(dx: -radius, dy: -radius)))
            i += 3 + count * 2
        }
        let paint = map.markings
        i = 0
        while i < paint.count {
            let count = Int(paint[i])
            decks[Int(map.markingLevels[markings.count])].markings.append(markings.count)
            let path = paint.path(i + 3, count)
            // Even the widest bus stripe is under two metres at zoom 0.65.
            markings.append((Int(paint[i + 1]), paint[i + 2], path, path.boundingBox.insetBy(dx: -1, dy: -1)))
            i += 3 + count * 2
        }
    }
}

// The simulation orders the centre line in the direction of traffic.
struct RoadArrow {
    let point: CGPoint
    let angle: CGFloat
    let length: CGFloat

    init?(_ line: [Float], offset: Int, count: Int) {
        guard count >= 2 else { return nil }
        let middle = offset + 2 * (count / 2)
        let a = line.point(middle - 2)
        let b = line.point(middle)
        let last = line.point(offset + 2 * (count - 1))
        let first = line.point(offset)
        length = hypot(last.x - first.x, last.y - first.y)
        angle = atan2(b.y - a.y, b.x - a.x)
        point = count.isMultiple(of: 2) ? CGPoint(x: (a.x + b.x) / 2, y: (a.y + b.y) / 2) : b
    }
}

extension Array where Element == Float {
    func point(_ i: Int) -> CGPoint { CGPoint(x: CGFloat(self[i]), y: CGFloat(self[i + 1])) }
    func path(_ offset: Int, _ count: Int) -> CGPath {
        let path = CGMutablePath()
        for i in 0..<count {
            let p = point(offset + i * 2)
            if i == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
        return path
    }
}

// Keep the lens on the same side as the finger moves. At an edge, let
// it get smaller before switching sides. Leave room for the draft too.
struct Magnifier {
    enum Side { case above, below, left, right }
    let side: Side
    let center: CGPoint
    let frame: CGRect

    init(
        finger: CGPoint, bounds: CGRect, avoiding lines: [[CGPoint]] = [], previous: Side? = nil
    ) {
        let area = bounds.insetBy(dx: 8, dy: 8)
        let order: [Side] = bounds.height >= bounds.width
            ? [.above, .below, .right, .left] : [.right, .left, .above, .below]
        let limit = min(84, min(area.width, area.height) / 2)
        let minimum = min(60, limit)
        var best: (lens: Magnifier, score: CGFloat)?
        for side in order {
            let room: CGFloat
            switch side {
            case .above: room = finger.y - area.minY
            case .below: room = area.maxY - finger.y
            case .left: room = finger.x - area.minX
            case .right: room = area.maxX - finger.x
            }
            let radius = min(limit, (room - 42) / 2)
            guard radius >= minimum else { continue }
            for r in [radius, minimum] {
                let lens = Magnifier(side: side, radius: r, finger: finger, area: area)
                let blocked = lines.contains { lens.covers($0, radius: r + 12) }
                let score = (blocked ? -r : r) + (side == previous ? 24 : 0)
                if score > (best?.score ?? -.infinity) { best = (lens, score) }
                if !blocked || r == minimum { break }
            }
        }
        self = best?.lens ?? Magnifier(side: order[0], radius: minimum, finger: finger, area: area)
    }

    private init(side: Side, radius: CGFloat, finger: CGPoint, area: CGRect) {
        self.side = side
        var p = finger
        switch side {
        case .above: p.y -= radius + 42
        case .below: p.y += radius + 42
        case .left: p.x -= radius + 42
        case .right: p.x += radius + 42
        }
        let limits = area.insetBy(dx: radius, dy: radius)
        center = CGPoint(
            x: min(limits.maxX, max(limits.minX, p.x)),
            y: min(limits.maxY, max(limits.minY, p.y)))
        frame = CGRect(origin: center, size: .zero).insetBy(dx: -radius, dy: -radius)
    }

    private func covers(_ line: [CGPoint], radius: CGFloat) -> Bool {
        for (a, b) in zip(line, line.dropFirst()) {
            let dx = b.x - a.x, dy = b.y - a.y
            let x = center.x - a.x, y = center.y - a.y
            let t = min(1, max(0, (x * dx + y * dy) / max(0.001, dx * dx + dy * dy)))
            if hypot(x - t * dx, y - t * dy) < radius { return true }
        }
        return false
    }
}

// A stroke is measured in world coordinates. Finger tolerances stay the
// same size on screen at every zoom.
struct Stroke {
    let origin: CGPoint
    let zoom: CGFloat
    private(set) var point: CGPoint
    private(set) var dragged = false
    private(set) var trace: [CGPoint] = []

    init(_ point: CGPoint, zoom: CGFloat) {
        self.origin = point
        self.point = point
        self.zoom = zoom
    }

    var reach: Float { Float(min(36, max(3, 16 / zoom))) }

    mutating func move(_ next: CGPoint) {
        point = next
        if hypot(next.x - origin.x, next.y - origin.y) * zoom > 6 { dragged = true }
        guard dragged else { return }
        // Keep long, slow drags cheap even on a high refresh rate display.
        if trace.count >= 128 { trace = stride(from: 0, to: trace.count, by: 2).map { trace[$0] } }
        trace.append(next)
    }

    func near(_ start: CGPoint) -> Bool {
        hypot(point.x - start.x, point.y - start.y) * zoom < 14
    }

    func shape(from start: CGPoint, holdRadius: Bool = false) -> StreetShape {
        guard dragged else { return .straight }
        if hypot(origin.x - start.x, origin.y - start.y) * zoom > 22 {
            return .bend(x: Float(origin.x), y: Float(origin.y))
        }
        if holdRadius { return .follow }
        // On open ground a stroke can have no incoming road to follow.
        // Pull the curve through the middle of a deliberately bowed drag.
        let dx = point.x - start.x
        let dy = point.y - start.y
        let length = hypot(dx, dy)
        guard length > 0 else { return .follow }
        let offset = halfwayOffset(from: start, dx: dx / length, dy: dy / length, halfway: length / 2)
        guard abs(offset) * zoom > 5 else { return .follow }
        let pull = min(1.4, max(-1.4, 2 * offset / length))
        return .bend(x: Float(start.x + dx / 2 - dy * pull), y: Float(start.y + dy / 2 + dx * pull))
    }

    // Measure the bow where the finger crosses the perpendicular bisector.
    // Interpolate between touches so sparse samples still give the same bend.
    private func halfwayOffset(from start: CGPoint, dx: CGFloat, dy: CGFloat, halfway: CGFloat) -> CGFloat {
        var previousAlong: CGFloat = 0
        var previousOffset: CGFloat = 0
        for sample in trace {
            let x = sample.x - start.x, y = sample.y - start.y
            let along = x * dx + y * dy
            let offset = y * dx - x * dy
            if along >= halfway {
                let t = (halfway - previousAlong) / (along - previousAlong)
                return previousOffset + t * (offset - previousOffset)
            }
            previousAlong = along
            previousOffset = offset
        }
        return 0
    }
}

// A single, fixed-size image covers the whole town. Beyond its edges
// there is only grass, shaded if the town has locked land.
extension MapPaths {
    var overview: MapImageRegion {
        var world = CGRect.null
        for road in roads { world = world.union(road.bounds) }
        for (_, width, path) in terrain {
            let bank = width / 2 + 5
            world = world.union(path.boundingBox.insetBy(dx: -bank, dy: -bank))
        }
        let trees = snapshot.trees
        for i in stride(from: 0, to: trees.count, by: 3) {
            let r = CGFloat(trees[i + 2]) + 2
            world = world.union(CGRect(origin: trees.point(i), size: .zero).insetBy(dx: -r, dy: -r))
        }
        for lot in lots { world = world.union(lot.bounds) }
        for tile in unlocked { world = world.union(tile) }
        world = (world.isNull ? CGRect.zero : world).insetBy(dx: -8, dy: -8)
        let limit = MapImageRegion.side
        let scale = min(1, limit / max(world.width, world.height))
        let pixels = CGSize(
            width: min(limit, ceil(world.width * scale)), height: min(limit, ceil(world.height * scale)))
        return MapImageRegion(world: world, pixels: pixels)
    }

    var unlocked: [CGRect] {
        let map = snapshot
        guard map.tiles[0] == 1 else { return [] }
        let size = CGFloat(map.tiles[3])
        return stride(from: 0, to: map.unlocked.count, by: 2).map { i in
            let x = CGFloat(map.tiles[1]) + size * CGFloat(map.unlocked[i])
            let y = CGFloat(map.tiles[2]) + size * CGFloat(map.unlocked[i + 1])
            return CGRect(x: x - size / 2, y: y - size / 2, width: size, height: size)
        }
    }
}
