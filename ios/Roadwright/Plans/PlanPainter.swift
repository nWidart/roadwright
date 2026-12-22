import CoreGraphics
import Foundation

// A preview of a road as it will look, in the order of the web's
// map/road-plans.ts. The caller has the map's transform on `ctx`, so
// lengths are metres. It needs no UIKit, so the host checks can paint too.
struct PlanPainter {
    let ctx: CGContext
    let zoom, lane: CGFloat
    let art: FlatArt
    // On the tilted map, how far a level moves things on the ground plane.
    // The plan floats over the solid roads there, so it has no pillars.
    let lift: CGVector?
    private let map: FlatPainter

    // A refused road keeps one flat colour, so that it never looks built.
    static let flat = FlatArt.colour(0xde4946)
    private static let deck: CGFloat = 1.2
    private static let pillar: CGFloat = 1.3
    private static let pillarEvery: CGFloat = 26
    private static let pillarFrom: CGFloat = 0.35

    init(_ ctx: CGContext, zoom: CGFloat, lane: CGFloat, lift: CGVector? = nil, art: FlatArt = .shared) {
        self.ctx = ctx
        self.zoom = zoom
        self.lane = lane
        self.lift = lift
        self.art = art
        map = FlatPainter(ctx, zoom: zoom, scale: zoom * 3, art: art)
    }

    private func raised(_ x: Float, _ y: Float, _ height: Float) -> CGPoint {
        CGPoint(x: CGFloat(x) + (lift?.dx ?? 0) * CGFloat(height), y: CGFloat(y) + (lift?.dy ?? 0) * CGFloat(height))
    }

    private var ink: CGColor { art.ink }
    private var point: CGFloat { 1 / zoom }

    func draw(_ plan: FinishedPlan) {
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineJoin(.round)
        ctx.setLineCap(.butt)
        bridges(plan.bridges)
        roads(plan.roads)
        for slip in plan.slips where slip.points.count >= 4 {
            var line = PlanLine(slip.points, heights: Array(repeating: slip.height, count: slip.points.count / 2))
            if let lift { line = line.lifted(by: lift) }
            strip(line, edge: slip.outline, fill: refused(slip.outline) ? Self.flat : surface(slip.speed, slip.height))
        }
        for lane in plan.busLanes { bus(lane) }
        for building in plan.buildings { footprint(building) }
        turns(plan.turns)
        handles(plan)
    }

    func refused(_ colour: UInt32) -> Bool { Int(colour) == art.colours.REFUSED }

    // MARK: Roads

    private func stroke(_ path: CGPath, _ width: CGFloat, _ colour: CGColor) {
        ctx.setStrokeColor(colour)
        ctx.setLineWidth(width)
        ctx.addPath(path)
        ctx.strokePath()
    }

    static func mix(_ a: Int, _ b: Int, _ share: CGFloat) -> Int {
        [16, 8, 0].reduce(0) { sum, at in
            let from = CGFloat(a >> at & 255), to = CGFloat(b >> at & 255)
            return sum | Int((from + (to - from) * share).rounded()) << at
        }
    }

    private func surface(_ speed: Float, _ height: Float) -> CGColor { surface(speed, CGFloat(height)) }

    private func surface(_ speed: Float, _ height: CGFloat) -> CGColor {
        let levels = art.surface(speed).levels
        let low = min(max(0, Int(height)), levels.count - 1), high = min(low + 1, levels.count - 1)
        return FlatArt.colour(Self.mix(levels[low], levels[high], max(0, height - CGFloat(low))))
    }

    private struct Span {
        let road: PlannedRoad
        let line: PlanLine
        var width: CGFloat { CGFloat(road.width) }
    }

    // Lower roads come first. The outlines of a level lie under all its
    // surfaces, so a grid or a junction reads as one piece of road.
    private func roads(_ roads: [PlannedRoad]) {
        var lines = roads.compactMap { road -> (span: Span, levels: ClosedRange<Int>)? in
            let line = PlanLine(road.points, heights: road.heights, shift: road.strip ? 0 : CGFloat(road.shift))
            guard line.points.count > 1 else { return nil }
            return (Span(road: road, line: line), refused(road.outline) ? 0...0 : line.levels)
        }
        let shadows = lines.map(\.span.line.shadow)
        if let lift { lines = lines.map { (Span(road: $0.span.road, line: $0.span.line.lifted(by: lift)), $0.levels) } }
        let kerb = art.kerb
        for level in 0...PlanLine.highest {
            // The whole shadow falls before the ramp is painted, or the high
            // half would put a dark bar on the low half.
            for ((span, levels), shadow) in zip(lines, shadows) where levels.lowerBound == level && levels.upperBound > 0 {
                stroke(shadow, span.width + 2 * (Self.deck + kerb), ink.copy(alpha: 0.384)!)
            }
            let spans = lines.flatMap { span, levels -> [Span] in
                guard levels.contains(level) else { return [] }
                if levels.count == 1 { return [span] }
                return span.line.stretches(at: level).map { Span(road: span.road, line: $0) }
            }
            guard !spans.isEmpty else { continue }
            if level > 0, lift == nil { pillars(spans) }
            let pieces = spans.flatMap { span in
                refused(span.road.outline) ? [(span, span.line.path(), CGFloat(0))]
                    : span.line.runs.map { (span, $0.path, $0.height) }
            }
            let rim = max(0.35, 2.2 * point)
            for (span, path, height) in pieces {
                let deck = level > 0 ? Self.deck * min(1, height / Self.pillarFrom) : 0
                let edges = refused(span.road.outline) ? [] : [(deck + kerb + rim * 0.6, FlatArt.colour(Int(span.road.outline)))]
                stroke(path, span.width + 2 * (deck + kerb + rim), ink)
                for (edge, colour) in edges { stroke(path, span.width + 2 * edge, colour) }
                if deck > 0 { stroke(path, span.width + 2 * deck, FlatArt.colour(art.colours.BRIDGE)) }
                stroke(path, span.width + 1.2 * kerb, ink)
            }
            for (span, path, height) in pieces {
                stroke(path, span.width, refused(span.road.outline) ? Self.flat : surface(span.road.speed, height))
            }
            for span in spans { paint(span) }
        }
    }

    private func pillars(_ spans: [Span]) {
        let legs = CGMutablePath()
        for span in spans {
            let side = span.width / 2 + Self.deck / 2
            span.line.walk(from: Self.pillarEvery / 2, every: Self.pillarEvery) { p, along in
                guard p.h >= Self.pillarFrom else { return }
                for side in [side, -side] {
                    let foot = CGPoint(x: p.x - along.dy * side, y: p.y + along.dx * side)
                    legs.move(to: foot)
                    legs.addLine(to: CGPoint(x: foot.x + p.h * PlanLine.fall, y: foot.y + p.h * PlanLine.fall))
                }
            }
        }
        ctx.setLineCap(.round)
        stroke(legs, Self.pillar + 2 * art.kerb, ink)
        stroke(legs, Self.pillar, FlatArt.colour(art.colours.PILLAR))
        ctx.setLineCap(.butt)
    }

    // The centre, lane, shoulder and edge lines of the finished road. Stop
    // lines and turn arrows belong to the junction, once it stands.
    private func paint(_ span: Span) {
        let road = span.road, width = span.width
        let light = art.surface(road.speed).light
        let lanes = Int((width / lane).rounded())
        if !road.strip && !refused(road.outline) {
            var lines = [FlatScene.Line]()
            func stripe(_ kind: Int, _ offset: CGFloat) {
                lines.append(FlatScene.Line(kind: kind, light: light, path: span.line.path(offset: offset)))
            }
            if road.shoulder { stripe(5, (lane - width) / 2) }
            for i in stride(from: road.shoulder ? 2 : 1, to: lanes, by: 1) {
                stripe(i == Int(road.backward) ? 0 : 2, CGFloat(i) * lane - width / 2)
            }
            if (road.speed * 3.6).rounded() >= 90 {
                stripe(6, 0.5 - width / 2)
                stripe(6, width / 2 - 0.5)
            }
            map.lines(lines)
        }
        // Use the middle lane, or the one just right of the middle.
        if road.backward == 0 {
            arrows(on: PlanLine(span.line, offset: road.strip || lanes % 2 == 1 ? 0 : lane / 2),
                   colour: (light ? art.paper : ink).copy(alpha: 0.95)!)
        }
    }

    // Frequent, so that a short plan shows its direction too.
    private func arrows(on line: PlanLine, colour: CGColor) {
        ctx.setFillColor(colour)
        line.walk(from: 8, every: 24) { p, along in
            let shape: [(CGFloat, CGFloat)] = [(-2.2, -0.3), (0.6, -0.3), (0.6, -0.9), (2.3, 0), (0.6, 0.9), (0.6, 0.3), (-2.2, 0.3)]
            ctx.addLines(between: shape.map { ahead, side in
                CGPoint(x: p.x + along.dx * ahead - along.dy * side, y: p.y + along.dy * ahead + along.dx * side)
            })
            ctx.closePath()
        }
        ctx.fillPath()
    }

    private func strip(_ line: PlanLine, edge: UInt32, fill: CGColor) {
        let path = line.path()
        stroke(path, lane + 3 * point, FlatArt.colour(Int(edge)))
        stroke(path, lane, fill)
    }

    private func bus(_ planned: PlannedBusLane) {
        var line = PlanLine(planned.points, heights: planned.heights)
        if let lift { line = line.lifted(by: lift) }
        guard let first = line.points.first, let last = line.points.last, line.points.count > 1 else { return }
        let no = refused(planned.colour)
        strip(line, edge: no ? planned.colour : 0x43d9ff, fill: no ? Self.flat : FlatArt.colour(Int(planned.colour)))
        arrows(on: line, colour: FlatArt.colour(0xffffff))
        let second = line.points[1], before = line.points[line.points.count - 2]
        for (p, q) in [(first, second), (last, before)] {
            let length = hypot(q.x - p.x, q.y - p.y)
            let out = CGVector(dx: (p.y - q.y) / length, dy: (q.x - p.x) / length)
            bar(CGPoint(x: p.x - out.dx * lane / 2, y: p.y - out.dy * lane / 2), out, lane, ink)
        }
    }

    private func bridges(_ rows: [Float]) {
        guard !rows.isEmpty else { return }
        for (extra, colour) in [(Self.deck + art.kerb, ink), (Self.deck, FlatArt.colour(art.colours.BRIDGE))] {
            rows.eachLine(1) { head, points in stroke(points.linePath, CGFloat(head[0]) + 2 * extra, colour) }
        }
        ctx.setFillColor(ink)
        rows.eachLine(1) { head, points in
            let rail = CGFloat(head[0]) / 2 + art.kerb + (Self.deck - art.kerb) / 2
            PlanLine(Array(points), heights: []).walk(from: 1.5, every: 4) { p, along in
                for side in [rail, -rail] {
                    ctx.addEllipse(in: CGRect(around: CGPoint(x: p.x - along.dy * side, y: p.y + along.dx * side), 0.38))
                }
            }
        }
        ctx.fillPath()
    }

    // MARK: Buildings

    // Where a building will stand, or the one that is in the way.
    func footprint(_ building: AffectedBuilding) {
        ctx.saveGState()
        ctx.translateBy(x: CGFloat(building.x), y: CGFloat(building.y))
        ctx.rotate(by: CGFloat(building.facing))
        let depth = CGFloat(building.depth), width = CGFloat(building.width)
        let box = CGRect(x: -depth / 2, y: -width / 2, width: depth, height: width)
        let colour = Int(building.colour)
        ctx.setFillColor(FlatArt.colour(colour, alpha: 0.5))
        ctx.fill(box)
        ctx.setStrokeColor(FlatArt.colour(Self.mix(colour, art.colours.INK, 0.45)))
        ctx.setLineWidth(3 * point)
        ctx.stroke(box)
        if building.effect == .removed {
            // A cross, so that the colour is not the only sign.
            ctx.move(to: CGPoint(x: box.minX, y: box.minY))
            ctx.addLine(to: CGPoint(x: box.maxX, y: box.maxY))
            ctx.move(to: CGPoint(x: box.maxX, y: box.minY))
            ctx.addLine(to: CGPoint(x: box.minX, y: box.maxY))
            ctx.strokePath()
        }
        ctx.restoreGState()
    }

    // MARK: Handles, in points

    private func turns(_ turns: [PlannedTurn]) {
        ctx.setLineCap(.round)
        for added in [false, true] {
            let same = turns.filter { $0.added == added }
            guard let first = same.first else { continue }
            let path = CGMutablePath()
            for turn in same { path.addPath(turn.points[...].linePath) }
            stroke(path, 3.5 * point, ink.copy(alpha: 0.45)!)
            stroke(path, 2 * point, FlatArt.colour(Int(first.colour), alpha: 0.95))
        }
        ctx.setLineCap(.butt)
    }

    private func handles(_ plan: FinishedPlan) {
        ctx.setLineCap(.round)
        plan.ruler.eachRow(6) { tick in
            let length = (tick[5] > 0 ? 10 : 5) * point
            let foot = raised(tick[0], tick[1], tick[4])
            ctx.move(to: foot)
            ctx.addLine(to: CGPoint(x: foot.x + CGFloat(tick[2]) * length, y: foot.y + CGFloat(tick[3]) * length))
        }
        ctx.setStrokeColor(ink.copy(alpha: 0.85)!)
        ctx.setLineWidth(1.5 * point)
        ctx.strokePath()
        for slip in plan.slips {
            bar(raised(slip.x, slip.y, slip.height), CGVector(dx: CGFloat(slip.outX), dy: CGFloat(slip.outY)),
                lane, FlatArt.colour(Int(slip.outline)))
        }
        if let end = plan.widthBar {
            bar(raised(end.x, end.y, end.height), CGVector(dx: CGFloat(end.outX), dy: CGFloat(end.outY)),
                CGFloat(end.width), FlatArt.colour(Int(plan.roads.first?.outline ?? 0x43d9ff)))
        }
        plan.marks.eachRow(4) { mark($0) }
    }

    // As wide as the lane or the road, with a tick at each kerb.
    private func bar(_ from: CGPoint, _ out: CGVector, _ width: CGFloat, _ colour: CGColor) {
        let to = CGPoint(x: from.x + out.dx * width, y: from.y + out.dy * width)
        let tick = CGVector(dx: -out.dy * 5 * point, dy: out.dx * 5 * point)
        let path = CGMutablePath()
        path.move(to: from)
        path.addLine(to: to)
        for p in [from, to] {
            path.move(to: CGPoint(x: p.x - tick.dx, y: p.y - tick.dy))
            path.addLine(to: CGPoint(x: p.x + tick.dx, y: p.y + tick.dy))
        }
        ctx.setLineCap(.round)
        stroke(path, 5 * point, ink)
        stroke(path, 2.5 * point, colour)
        ctx.setLineCap(.butt)
    }

    private func mark(_ row: ArraySlice<Float>) {
        let place = raised(row[0], row[1], row[3])
        let colour: Int, radius: CGFloat, filled: Bool
        switch Int(row[2]) {
        case 0: (colour, radius, filled) = (0xffffff, 5, false)
        case 1: (colour, radius, filled) = (art.colours.MEETS, 9, false)
        case 2: (colour, radius, filled) = (art.colours.MEETS, 6, true)
        case 3: (colour, radius, filled) = (0xffffff, 5, true)
        case 4: (colour, radius, filled) = (art.colours.REFUSED, 12, false)
        // A deck already shows a pass. Keep the marks for what connects.
        default: return
        }
        let circle = CGPath(ellipseIn: CGRect(around: place, radius * point), transform: nil)
        if filled {
            ctx.setFillColor(FlatArt.colour(colour))
            ctx.addPath(circle)
            ctx.fillPath()
            stroke(circle, 2.5 * point, ink)
        } else {
            stroke(circle, 6 * point, ink)
            stroke(circle, 3 * point, FlatArt.colour(colour))
        }
    }
}
