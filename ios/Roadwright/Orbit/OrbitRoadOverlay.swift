import CoreGraphics
import Foundation

// Keep the points in traffic order so the same path supplies the deck,
// its direction arrow and the height of any crossings.
struct OrbitRoadProjection {
    let camera: OrbitCamera
    let center: CGPoint
    let levelHeight: Double

    struct Road {
        let world: [CGPoint]
        let levels: [Double]
        let points: [CGPoint]
    }

    func point(_ point: CGPoint, level: Double) -> CGPoint {
        camera.project(point, height: level * levelHeight, center: center)
    }

    func line(_ data: [Float], from: Double, to: Double) -> [CGPoint] {
        road(data, from: from, to: to)?.points ?? []
    }

    func road(_ data: [Float], from: Double, to: Double, heights: [Float] = []) -> Road? {
        var world = [CGPoint]()
        var levels = [Double]()
        let sampled = heights.count * 2 == data.count
        var distance = 0.0
        for i in stride(from: 0, to: data.count - 1, by: 2) {
            let p = data.point(i)
            if let last = world.last {
                let step = hypot(p.x - last.x, p.y - last.y)
                if step < 0.001 { continue }
                distance += step
            }
            world.append(p)
            levels.append(sampled ? Double(heights[i / 2]) : distance)
        }
        guard distance > 0 else { return nil }
        // Layout pieces carry just their two end levels. A single road can
        // have a flat approach, so prefer Rust's height at each sample.
        if !sampled {
            levels = levels.map { from + (to - from) * ($0 / distance) }
        }
        return Road(world: world, levels: levels, points: zip(world, levels).map { point($0, level: $1) })
    }

    func roads(line: [Float], paths: [[Float]], from: Double, to: Double,
               flipped: Bool, paired: Bool, heights: [Float] = []) -> [Road] {
        if paths.isEmpty {
            let single = road(line, from: flipped ? to : from, to: flipped ? from : to, heights: heights)
            return single.map { [$0] } ?? []
        }
        // A divided road lists all outbound pieces first, then each return
        // piece in traffic order. The straight median only locates the pins.
        return paths.enumerated().compactMap { i, path in
            if heights.count == 2 * paths.count {
                return road(path, from: Double(heights[2 * i]), to: Double(heights[2 * i + 1]))
            }
            let reverse = flipped || (paired && i >= paths.count / 2)
            return road(path, from: reverse ? to : from, to: reverse ? from : to)
        }
    }

    func slipLevel(end: UInt8, flipped: Bool, from: Double, to: Double) -> Double {
        let pin: UInt8 = flipped ? 1 : 0
        return end == pin ? from : to
    }

    func surface(_ road: Road, width: CGFloat) -> CGPath {
        let path = CGMutablePath()
        if width * camera.camera.zoom < 3 {
            // Keep a visible core even at town scale.
            path.addLines(between: road.points)
            return path.copy(strokingWithWidth: 3, lineCap: .round, lineJoin: .round, miterLimit: 1)
        }
        path.addLines(between: outline(road, width: width))
        path.closeSubpath()
        return path
    }

    // Match the limited joins in OrbitMeshRoads. Offsetting in world space
    // lets the visible width shrink as the camera tilts toward the road.
    func outline(_ road: Road, width: CGFloat) -> [CGPoint] {
        var left = [CGPoint](), right = [CGPoint]()
        var previous = CGPoint.zero
        for (i, p) in road.world.enumerated() {
            var next = CGPoint.zero
            if i + 1 < road.world.count {
                let q = road.world[i + 1]
                let length = hypot(q.x - p.x, q.y - p.y)
                next = CGPoint(x: (p.y - q.y) / length, y: (q.x - p.x) / length)
            }
            let scale = width / 2 / max(0.5, 1 + previous.x * next.x + previous.y * next.y)
            let x = (previous.x + next.x) * scale, y = (previous.y + next.y) * scale
            left.append(point(CGPoint(x: p.x + x, y: p.y + y), level: road.levels[i]))
            right.append(point(CGPoint(x: p.x - x, y: p.y - y), level: road.levels[i]))
            previous = next
        }
        return left + right.reversed()
    }

    func guides(_ data: [Float], start: CGPoint?, from: Double, to: Double, runOn: CGFloat = 32) -> [CGPoint] {
        var points = [CGPoint]()
        for i in stride(from: 0, to: data.count - 3, by: 4) {
            let a = data.point(i)
            // A guide along a ramp starts at the pin. Other alignments
            // belong to the plane on which the finger is aiming.
            let origin = point(a, level: a == start ? from : to)
            let end = point(data.point(i + 2), level: to)
            let dx = end.x - origin.x, dy = end.y - origin.y
            let length = hypot(dx, dy)
            guard length > 0.001 else { continue }
            points.append(origin)
            points.append(CGPoint(x: end.x + dx / length * runOn, y: end.y + dy / length * runOn))
        }
        return points
    }

    func level(at p: CGPoint, roads: [Road]) -> Double {
        var nearest = CGFloat.infinity
        var level = 0.0
        for road in roads {
            for j in 1..<road.world.count {
                let a = road.world[j - 1], b = road.world[j]
                let dx = b.x - a.x, dy = b.y - a.y
                let x = p.x - a.x, y = p.y - a.y
                let t = min(1, max(0, (x * dx + y * dy) / (dx * dx + dy * dy)))
                let distance = hypot(x - t * dx, y - t * dy)
                if distance < nearest {
                    nearest = distance
                    let start = road.levels[j - 1]
                    level = start + (road.levels[j] - start) * t
                }
            }
        }
        return level
    }

    func crossings(_ data: [Float], roads: [Road]) -> [Float] {
        var marks = [Float]()
        for i in stride(from: 0, to: data.count - 2, by: 3) where data[i + 2] >= 3 {
            let p = data.point(i)
            let screen = point(p, level: level(at: p, roads: roads))
            marks.append(contentsOf: [Float(screen.x), Float(screen.y), data[i + 2]])
        }
        return marks
    }
}

#if canImport(UIKit)
import UIKit

@MainActor
enum OrbitRoadOverlay {
    private static let ink = paint(0x2b3350)
    private static let gold = paint(0xffd84d)
    private static let refused = paint(0xde4946)

    private static func color(_ level: Double, allowed: Bool = true) -> UIColor {
        allowed ? RoadDecks.color(Int(level.rounded()), ground: gold) : refused
    }

    static func draw(in ctx: CGContext, session: Session, camera: OrbitCamera, center: CGPoint) {
        guard session.bar == .street, session.roadMode == .draw,
              let map = session.map, let orbit = map.snapshot.orbit else { return }
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(orbit.levelHeight))
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineJoin(.round)
        ctx.setLineCap(.round)
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10, dy: -10)
        for end in map.ends {
            let level = Double(end.level)
            let p = view.point(end.point, level: level)
            if visible.contains(p) {
                MapHighlight.ring(ctx, at: p, radius: 6, color: color(level), zoom: 1)
            }
        }

        if let target = session.target {
            let level = Double(target.level)
            let p = CGPoint(x: CGFloat(target.x), y: CGFloat(target.y))
            guides(ctx, view.guides(target.guides, start: nil, from: level, to: level))
            dot(ctx, view.point(p, level: level), color(level, allowed: target.allowed))
        }
        guard let start = session.drawingStart else { return }
        let from = Double(session.preview?.fromLevel ?? session.options.startLevel)
        let pin = view.point(start, level: from)
        if let draft = session.preview, draft.line.count >= 4 {
            let to = Double(draft.toLevel)
            guides(ctx, view.guides(draft.guides, start: start, from: from, to: to))
            // A bend is picked on the destination plane, like the end.
            let handle = session.corner.map { view.point($0, level: to) }
            if let bend = handle {
                guides(ctx, [pin, bend, bend, view.point(draft.fingerEnd, level: to)])
            }
            drawDraft(draft, in: ctx, view: view, width: CGFloat(session.road.width),
                      laneWidth: CGFloat(map.snapshot.laneWidth), oneWay: session.road.backward == 0,
                      paired: session.paired, allowed: draft.allowed)
            if let handle { dot(ctx, handle, color(to, allowed: draft.allowed), radius: 6) }
        }
        if session.options.continuing {
            let circle = CGRect(origin: pin, size: .zero).insetBy(dx: -14, dy: -14)
            ctx.setFillColor(ink.cgColor)
            ctx.fillEllipse(in: circle)
            ctx.setStrokeColor(color(from).cgColor)
            ctx.setLineWidth(3)
            ctx.strokeEllipse(in: circle)
            ctx.strokeLineSegments(between: [
                CGPoint(x: pin.x - 7, y: pin.y), CGPoint(x: pin.x + 7, y: pin.y),
                CGPoint(x: pin.x, y: pin.y - 7), CGPoint(x: pin.x, y: pin.y + 7)
            ])
        } else {
            dot(ctx, pin, color(from))
        }
    }

    // The highway tools can refuse a draft even when the street itself fits.
    // Keep its geometry at the proposed heights and change only the paint.
    static func drawDraft(_ draft: StreetPreview, in ctx: CGContext, view: OrbitRoadProjection,
                          width: CGFloat, laneWidth: CGFloat, oneWay: Bool, paired: Bool, allowed: Bool) {
        guard draft.line.count >= 4 else { return }
        let from = Double(draft.fromLevel), to = Double(draft.toLevel)
        // The markup has drawn the finished look already.
        let planned = draft.finished != nil
        for (lane, end) in planned ? [] : Array(zip(draft.slips, draft.slipLaneEnds)) {
            let level = view.slipLevel(end: end, flipped: draft.flipped, from: from, to: to)
            road(lane, in: ctx, view: view, width: laneWidth, oneWay: true,
                 from: level, to: level, allowed: allowed)
        }
        let roads = view.roads(line: draft.line, paths: draft.paths, from: from, to: to,
                               flipped: draft.flipped, paired: paired, heights: draft.heights)
        for road in planned ? [] : roads {
            drawRoad(road, in: ctx, view: view, width: width, oneWay: oneWay, allowed: allowed)
        }
        RoadDecks.crossings(view.crossings(draft.marks, roads: roads), in: ctx, zoom: 1)
        dot(ctx, view.point(draft.fingerEnd, level: to), color(to, allowed: allowed))
    }

    static func road(_ line: [Float], in ctx: CGContext, view: OrbitRoadProjection, width: CGFloat,
                     oneWay: Bool, from: Double, to: Double, allowed: Bool) {
        guard let road = view.road(line, from: from, to: to) else { return }
        drawRoad(road, in: ctx, view: view, width: width, oneWay: oneWay, allowed: allowed)
    }

    static func drawRoad(_ road: OrbitRoadProjection.Road, in ctx: CGContext,
                                 view: OrbitRoadProjection, width: CGFloat, oneWay: Bool, allowed: Bool) {
        let path = view.surface(road, width: width)
        guard path.boundingBox.intersects(ctx.boundingBoxOfClipPath.insetBy(dx: -8, dy: -8)) else { return }
        let start = color(road.levels.first!, allowed: allowed), end = color(road.levels.last!, allowed: allowed)
        ctx.saveGState()
        ctx.setLineJoin(.round)
        ctx.setStrokeColor(ink.cgColor)
        ctx.setLineWidth(3)
        ctx.addPath(path)
        ctx.strokePath()
        ctx.addPath(path)
        if start != end, let gradient = CGGradient(colorsSpace: nil, colors: [start.cgColor, end.cgColor] as CFArray,
                                                   locations: nil) {
            ctx.clip()
            ctx.drawLinearGradient(gradient, start: road.points.first!, end: road.points.last!,
                                   options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
        } else {
            ctx.setFillColor(start.cgColor)
            ctx.fillPath()
        }
        ctx.restoreGState()
        if oneWay {
            let line = road.points.flatMap { [Float($0.x), Float($0.y)] }
            if let arrow = RoadArrow(line, offset: 0, count: road.points.count) {
                MapArtwork().direction(ctx, arrow, zoom: 1)
            }
        }
    }

    private static func guides(_ ctx: CGContext, _ points: [CGPoint]) {
        guard !points.isEmpty else { return }
        ctx.saveGState()
        ctx.setLineDash(phase: 0, lengths: [5, 5])
        ctx.setStrokeColor(ink.withAlphaComponent(0.7).cgColor)
        ctx.setLineWidth(3)
        ctx.strokeLineSegments(between: points)
        ctx.setStrokeColor(UIColor.white.cgColor)
        ctx.setLineWidth(1.25)
        ctx.strokeLineSegments(between: points)
        ctx.restoreGState()
    }

    private static func dot(_ ctx: CGContext, _ p: CGPoint, _ color: UIColor, radius: CGFloat = 9) {
        let circle = CGRect(origin: p, size: .zero).insetBy(dx: -radius, dy: -radius)
        ctx.setFillColor(color.cgColor)
        ctx.fillEllipse(in: circle)
        ctx.setStrokeColor(ink.cgColor)
        ctx.setLineWidth(2)
        ctx.strokeEllipse(in: circle)
        ctx.setFillColor(ink.cgColor)
        ctx.fillEllipse(in: CGRect(origin: p, size: .zero).insetBy(dx: -2, dy: -2))
    }
}
#endif
