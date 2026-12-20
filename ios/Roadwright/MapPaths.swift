import CoreGraphics
import Foundation

extension Camera {
    static func fitting(_ frame: CGRect, in bounds: CGRect) -> Camera {
        let zoom = min(bounds.width / frame.width, bounds.height / frame.height)
        return Camera(x: frame.midX, y: frame.midY, zoom: max(0.03, min(3, zoom)))
    }

    func revealing(_ point: CGPoint, above sheet: CGRect, center: CGPoint) -> Camera {
        let screen = CGPoint(x: center.x + (point.x - x) * zoom, y: center.y + (point.y - y) * zoom)
        let margin = sheet.insetBy(dx: -24, dy: -24)
        guard margin.contains(screen) else { return self }
        var next = self
        if margin.minX > 0 && screen.x - margin.minX < screen.y - margin.minY {
            next.x += (screen.x - margin.minX) / zoom
        } else {
            next.y += (screen.y - margin.minY) / zoom
        }
        return next
    }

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

    struct Surface {
        let path: CGPath
        let bounds: CGRect
        let startSpeed, endSpeed: Float
        var speed: Float { min(startSpeed, endSpeed) }
        let width: CGFloat
        let from, to: Int
    }

    struct Deck {
        var surfaces: [Surface] = []
        var patches: [(path: CGPath, speed: Float)] = []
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
    struct End: Hashable {
        let x, y: Float
        let level: UInt8
        var point: CGPoint { CGPoint(x: CGFloat(x), y: CGFloat(y)) }
    }
    private(set) var ends: [End] = []
    private(set) var bridges: [(width: CGFloat, path: CGPath)] = []
    private(set) var boundary: [(CGPoint, CGPoint)] = []
    private(set) var directions: [RoadArrow] = []

    init(_ map: TownMap) {
        self.snapshot = map
        townPins = (try? JSONDecoder().decode([TownPin].self, from: Data(map.townPins.utf8))) ?? []
        let buildings = map.buildings
        lots = stride(from: 0, to: buildings.count, by: 6).map { i in
            let plot = map.plot(at: i)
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
        let spans = map.bridges
        i = 0
        while i < spans.count {
            let count = Int(spans[i])
            bridges.append((CGFloat(spans[i + 1]), spans.path(i + 2, count)))
            i += 2 + count * 2
        }
        var degree: [End: Int] = [:]
        let streets = map.roads
        i = 0
        while i < streets.count {
            let count = Int(streets[i])
            let index = 2 * roads.count
            let last = i + 3 + 2 * (count - 1)
            degree[End(x: streets[i + 3], y: streets[i + 4], level: map.levels[index]), default: 0] += 1
            degree[End(x: streets[last], y: streets[last + 1], level: map.levels[index + 1]), default: 0] += 1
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
        ends = degree.compactMap { $1 == 1 ? $0 : nil }
        boundary = Self.outerEdges(unlocked)
        readPavement(map, degree: degree)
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

    // Keep the original roads for editing and arrows. A road may need
    // several strips of pavement, including a taper under its neighbour.
    private func readPavement(_ map: TownMap, degree: [End: Int]) {
        let strips = map.surfaces
        var i = 0, end = 0
        while i < strips.count {
            let count = Int(strips[i])
            let path = strips.path(i + 4, count)
            let width = CGFloat(strips[i + 2])
            let radius = (width + 3) / 2
            let from = Int(map.surfaceLevels[end]), to = Int(map.surfaceLevels[end + 1])
            decks[max(from, to)].surfaces.append(Surface(
                path: path, bounds: path.boundingBox.insetBy(dx: -radius, dy: -radius),
                startSpeed: strips[i + 1], endSpeed: strips[i + 3], width: width, from: from, to: to))
            end += 2
            i += 4 + count * 2
        }
        // As on the web, draw strips narrower than two lanes first.
        // Faster roads then cover the start of the slip road at a fork.
        let twoLanes = 2 * CGFloat(map.laneWidth)
        for level in decks.indices {
            decks[level].surfaces.sort { a, b in
                if (a.width < twoLanes) != (b.width < twoLanes) { return a.width < b.width }
                return a.speed < b.speed
            }
        }

        let patches = map.patches
        i = 0
        var index = 0
        while i < patches.count {
            let count = Int(patches[i]), radius = CGFloat(patches[i + 1])
            let level = Int(map.patchLevels[index])
            let speed = patches[i + 2]
            let path = CGMutablePath()
            path.addPath(patches.path(i + 5, count))
            let node = End(x: patches[i + 3], y: patches[i + 4], level: map.patchLevels[index])
            if count == 2 && degree[node] != 1 {
                // A straight join has no area. Cover the hairline between
                // two antialiased butt ends without rounding a dead end.
                let seam = path.copy(strokingWithWidth: 1, lineCap: .butt, lineJoin: .round, miterLimit: 1)
                decks[level].patches.append((seam, speed))
            } else {
                path.closeSubpath()
                decks[level].patches.append((path, speed))
            }
            if radius > 0 {
                let box = CGRect(origin: patches.point(i + 3), size: .zero).insetBy(dx: -radius, dy: -radius)
                decks[level].patches.append((CGPath(ellipseIn: box, transform: nil), speed))
            }
            index += 1
            i += 5 + count * 2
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
    // Keep the finger separate from the target sent to Rust. Snapping
    // either end must not add travel or a bow to the finger's path.
    struct Projection {
        let worldOrigin: CGPoint
        let screenOrigin: CGPoint
        let projectPin: @Sendable (CGPoint) -> CGPoint
        let areaScale: CGFloat
        var levelRise: CGFloat = 0
    }

    let origin: CGPoint
    let zoom: CGFloat
    private let projection: Projection?
    private var screenPoint: CGPoint?
    private(set) var point: CGPoint
    // nil means a 2D pick. A 3D miss must never fall back to a road underneath.
    var orbitBuilding = false
    var orbitRoad: UInt32?
    var orbitHeight: Double?
    var orbitTrace: [UInt32] = []
    var placingPin = false
    private(set) var drawsFromOrigin = false
    private(set) var dragged = false
    private(set) var trace: [CGPoint] = []

    init(_ point: CGPoint, zoom: CGFloat, projection: Projection? = nil) {
        self.origin = point
        self.point = point
        self.zoom = zoom
        self.projection = projection
        screenPoint = projection?.screenOrigin
    }

    // A wider inspection tap must never change where construction snaps.
    var inspectionReach: Float { Float(min(36, max(3, 22 / zoom))) }
    var reach: Float { Float(min(36, max(3, 16 / zoom))) }

    private var travel: CGFloat {
        if let screenPoint, let projection {
            return hypot(screenPoint.x - projection.screenOrigin.x, screenPoint.y - projection.screenOrigin.y)
        }
        return hypot(point.x - origin.x, point.y - origin.y) * zoom
    }

    mutating func move(_ next: CGPoint, screen: CGPoint? = nil, target: CGPoint? = nil) {
        point = target ?? next
        screenPoint = screen
        let distance = travel
        if distance > 6 { dragged = true }
        // Once drawing, returning to the start cancels instead of moving the pin.
        if distance > 22 && !placingPin { drawsFromOrigin = true }
        guard dragged else { return }
        // A lift can repeat the last sample. Keep the preview's exact trace.
        if projection != nil && trace.last == next { return }
        // Keep long, slow drags cheap even on a high refresh rate display.
        if trace.count >= 128 {
            let kept = stride(from: 0, to: trace.count, by: 2)
            // Road ids also include the origin, which is separate from trace.
            if let first = orbitTrace.first {
                orbitTrace = [first] + kept.map { orbitTrace[$0 + 1] }
            }
            trace = kept.map { trace[$0] }
        }
        trace.append(next)
        if let orbitRoad { orbitTrace.append(orbitRoad) }
    }

    private func distanceToPin(_ start: CGPoint, from world: CGPoint, screen: CGPoint?) -> CGFloat {
        if let screen, let projection {
            let pin = projection.projectPin(start)
            return hypot(screen.x - pin.x, screen.y - pin.y)
        }
        return hypot(world.x - start.x, world.y - start.y) * zoom
    }

    // Stops and junctions are finger-sized targets, even on a tilted map.
    func screenDistance(to target: CGPoint, level: UInt8 = 0) -> CGFloat {
        guard let screenPoint, let projection else {
            return hypot(target.x - point.x, target.y - point.y) * zoom
        }
        let p = projection.projectPin(target)
        return hypot(p.x - screenPoint.x, p.y - CGFloat(level) * projection.levelRise - screenPoint.y)
    }

    func near(_ start: CGPoint) -> Bool {
        distanceToPin(start, from: point, screen: screenPoint) < 14
    }

    func shape(from start: CGPoint, holdRadius: Bool = false) -> StreetShape {
        guard dragged else { return .straight }
        if distanceToPin(start, from: origin, screen: projection?.screenOrigin) > 22 {
            let corner = projection?.worldOrigin ?? origin
            return .bend(x: Float(corner.x), y: Float(corner.y))
        }
        if holdRadius { return .follow }
        // On open ground a stroke can have no incoming road to follow.
        // Pull the curve through the middle of a deliberately bowed drag.
        let base = projection?.worldOrigin ?? start
        guard let tip = trace.last else { return .follow }
        let dx = tip.x - base.x
        let dy = tip.y - base.y
        let length = hypot(dx, dy)
        guard length > 0 else { return .follow }
        let offset = halfwayOffset(from: base, dx: dx / length, dy: dy / length, halfway: length / 2)
        var scale = zoom
        if let projection {
            // Projected area divided by projected length gives the
            // perpendicular distance to the chord, even on a diagonal.
            let span = travel
            guard span > 0 else { return .follow }
            scale = length * projection.areaScale / span
        }
        // A trip through the inverse projection can put an exact 5 pt
        // displacement just above the threshold.
        let tolerance: CGFloat = projection == nil ? 0 : 1e-8
        guard abs(offset) * scale > 5 + tolerance else { return .follow }
        let pull = min(1.4, max(-1.4, 2 * offset / length))
        return .bend(x: Float((start.x + point.x) / 2 - dy * pull),
                     y: Float((start.y + point.y) / 2 + dx * pull))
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
    private static func outerEdges(_ tiles: [CGRect]) -> [(CGPoint, CGPoint)] {
        var boundary: [(CGPoint, CGPoint)] = []
        for tile in tiles {
            let corners = [tile.origin, CGPoint(x: tile.maxX, y: tile.minY),
                           CGPoint(x: tile.maxX, y: tile.maxY), CGPoint(x: tile.minX, y: tile.maxY)]
            for (a, b) in zip(corners, corners.dropFirst() + [tile.origin]) {
                // Reflect the tile centre across this edge.
                let neighbour = CGPoint(x: a.x + b.x - tile.midX, y: a.y + b.y - tile.midY)
                if !tiles.contains(where: { $0.contains(neighbour) }) { boundary.append((a, b)) }
            }
        }
        return boundary
    }

    var openingFrame: CGRect {
        var frame = CGRect.null
        for road in roads { frame = frame.union(road.bounds) }
        for lot in lots { frame = frame.union(lot.bounds) }
        if !frame.isNull { return frame.insetBy(dx: -48, dy: -48) }
        let tile = snapshot.tiles
        let radius = CGFloat(tile[3]) / 2
        return CGRect(origin: tile.point(1), size: .zero).insetBy(dx: -radius, dy: -radius)
    }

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

extension TownMap {
    func plot(at i: Int) -> Plot {
        let designs = orbit?.designs ?? []
        return Plot(design: designs.indices.contains(i / 6) ? designs[i / 6] : 0,
                    x: buildings[i], y: buildings[i + 1], facing: buildings[i + 2],
                    width: buildings[i + 4], depth: buildings[i + 5], model: UInt32(buildings[i + 3]))
    }
}
