import CoreGraphics
import Foundation

struct OrbitRoadChanges {
    let camera: OrbitCamera
    let center: CGPoint
    let map: MapPaths
    let mode: RoadMode?

    private var view: OrbitRoadProjection {
        OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(map.snapshot.orbit?.levelHeight ?? 5))
    }

    private struct Hit {
        var road = UInt32.max
        var distance = CGFloat.infinity
        var height: Double?
        var point: CGPoint
    }

    func begin(_ screen: CGPoint) -> Stroke {
        let hit = pick(screen)
        let zoom = camera.camera.zoom
        let projection = Stroke.Projection(worldOrigin: hit.point, screenOrigin: screen,
            projectPin: { [camera, center] in camera.project($0, center: center) },
            areaScale: zoom * zoom * sin(camera.elevation))
        var stroke = Stroke(hit.point, zoom: zoom, projection: projection)
        stroke.orbitRoad = hit.road
        stroke.orbitHeight = hit.height
        stroke.orbitTrace = [hit.road]
        return stroke
    }

    func move(_ stroke: inout Stroke, to screen: CGPoint) {
        let hit = pick(screen)
        stroke.orbitRoad = hit.road
        stroke.orbitHeight = hit.height
        let count = stroke.trace.count
        stroke.move(hit.point, screen: screen)
        // Keep the segment ids aligned with Stroke's decimated samples.
        if count > stroke.trace.count {
            stroke.orbitTrace = [stroke.orbitTrace[0]] + stride(from: 1, through: count, by: 2).map { stroke.orbitTrace[$0] }
        }
        if stroke.trace.count == stroke.orbitTrace.count { stroke.orbitTrace.append(hit.road) }
    }

    private func streets(in bounds: CGRect, _ visit: (Int, OrbitRoadProjection.Road, CGFloat) -> Void) {
        let town = map.snapshot
        var offset = 0
        for (i, road) in map.roads.enumerated() {
            let start = offset + 3
            offset = start + 2 * Int(town.roads[offset])
            guard bounds.intersects(road.bounds),
                  let path = view.road(Array(town.roads[start..<offset]), from: Double(town.levels[i * 2]),
                                       to: Double(town.levels[i * 2 + 1])) else { continue }
            visit(i, path, road.width)
        }
    }

    // Orthographic projection preserves the fraction along each straight
    // span. Invert at that height to preserve which side of the road was hit.
    private func pick(_ screen: CGPoint) -> Hit {
        let ground = camera.world(screen, center: center)
        var best = Hit(point: ground)
        guard mode != .slips, let orbit = map.snapshot.orbit else { return best }
        let top = camera.world(screen, height: view.levelHeight * Double(map.decks.count - 1), center: center)
        let search = CGRect(origin: ground, size: .zero).union(CGRect(origin: top, size: .zero))
            .insetBy(dx: -36, dy: -36)
        streets(in: search) { index, road, width in
            guard index < orbit.roadIds.count else { return }
            for i in 1..<road.points.count {
                let a = road.points[i - 1], b = road.points[i]
                let dx = b.x - a.x, dy = b.y - a.y
                let x = screen.x - a.x, y = screen.y - a.y
                let length = dx * dx + dy * dy
                guard length > 0 else { continue }
                let t = min(1, max(0, (x * dx + y * dy) / length))
                let height = (road.levels[i - 1] + t * (road.levels[i] - road.levels[i - 1])) * view.levelHeight
                let touch = camera.world(screen, height: height, center: center)
                let p = road.world[i - 1], q = road.world[i]
                let u = q.x - p.x, v = q.y - p.y
                let along = min(1, max(0, ((touch.x - p.x) * u + (touch.y - p.y) * v) / (u * u + v * v)))
                let apart = hypot(touch.x - p.x - along * u, touch.y - p.y - along * v)
                let direct = apart <= width / 2
                let gap = hypot(x - t * dx, y - t * dy)
                guard direct || (gap <= 16 && apart <= 36) else { continue }
                let visible = direct ? height : -1
                let previous = best.height ?? -1
                guard visible > previous || (visible == previous && gap < best.distance) else { continue }
                // A bend and the centre of a roundabout are always on the ground.
                // Brushes cover the same world footprint on all decks.
                let point = mode == .reshape || (!direct && (mode?.cutting == true || mode == .clearTraffic))
                    ? ground : touch
                best = Hit(road: orbit.roadIds[index], distance: gap, height: direct ? height : nil, point: point)
            }
        }
        return best
    }
}

extension Stroke {
    func orbitEdit(_ mode: RoadMode, pin: RoadPin?) -> RoadEdit {
        guard let orbitRoad else { return roadEdit(mode, pin: pin) }
        switch mode {
        case .upgrade, .paint:
            return .projected(tool: mode == .upgrade ? .upgrade : .paint, path: roadPath,
                              roads: dragged ? orbitTrace : [orbitRoad])
        case .removeLane:
            return .projected(tool: .removeLane, path: [Float(point.x), Float(point.y)], roads: [orbitRoad])
        case .reshape, .addLane, .addBus:
            let tool: ProjectedTool = mode == .reshape ? .reshape : mode == .addBus ? .addBus : .addLane
            let end = [Float(point.x), Float(point.y)]
            if pin == nil && !dragged { return .projected(tool: tool, path: end, roads: [orbitRoad]) }
            // A pin placed in 2D still belongs to the original 2D planner.
            if let pin, pin.road == nil { return roadEdit(mode, pin: pin) }
            let start = [pin?.pickX ?? Float(origin.x), pin?.pickY ?? Float(origin.y)]
            return .projected(tool: tool, path: start + end,
                              roads: [pin?.road ?? orbitTrace[0], orbitRoad])
        default:
            return roadEdit(mode, pin: pin)
        }
    }
}

#if ORBIT_EXPLORATION && canImport(UIKit)
import UIKit

extension OrbitRoadChanges {
    @MainActor
    static func draw(in ctx: CGContext, session: Session, camera: OrbitCamera, center: CGPoint) {
        guard let map = session.map, let orbit = map.snapshot.orbit else { return }
        let mode = session.roadMode
        let input = OrbitRoadChanges(camera: camera, center: center, map: map, mode: mode)
        let view = input.view
        let zoom = camera.camera.zoom
        let ground = OrbitHighway.ground(camera: camera, center: center)
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10, dy: -10)
        let failed = session.roadRefused || mode.cutting || mode == .removeLane
        let gold = paint(0xffd84d)
        let color = failed ? paint(0xde4946) : gold
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineJoin(.round)
        ctx.setLineCap(.round)
        if session.bar == .removeRoad {
            guard let target = session.removal ?? session.removalPreview,
                  let i = orbit.roadIds.firstIndex(of: target.road) else { return }
            OrbitRoadOverlay.road(target.line, in: ctx, view: view, width: CGFloat(target.width),
                                  oneWay: false, from: Double(map.snapshot.levels[i * 2]),
                                  to: Double(map.snapshot.levels[i * 2 + 1]), allowed: false)
            return
        }
        guard session.bar == .street else { return }
        if mode == .clearTraffic {
            var brush = session.brush
            // The round brush covers the same area on every deck. Lift each
            // selected vehicle separately so the rings stay on the cars.
            for (i, level) in brush.levels.enumerated() {
                let p = view.point(brush.vehicles.point(i * 2), level: Double(level)).applying(ground.inverted())
                brush.vehicles[2 * i] = Float(p.x)
                brush.vehicles[2 * i + 1] = Float(p.y)
            }
            ctx.concatenate(ground)
            brush.draw(in: ctx, zoom: zoom)
            return
        }
        if mode == .reshape {
            for end in map.ends where end.level == 0 {
                let p = camera.project(end.point, center: center)
                if visible.contains(p) { MapHighlight.ring(ctx, at: p, radius: 6, color: gold, zoom: 1) }
            }
        }
        if mode.widening || mode == .paint || mode == .removeLane {
            ctx.saveGState()
            ctx.setLineDash(phase: 0, lengths: [4, 5])
            ctx.setLineWidth(1.5)
            ctx.setStrokeColor(gold.cgColor)
            let bounds = visible.applying(ground.inverted()).insetBy(dx: -36, dy: -36)
            input.streets(in: bounds) { _, path, width in
                guard width * zoom >= 7 else { return }
                ctx.addPath(view.surface(path, width: width))
                ctx.strokePath()
            }
            ctx.restoreGState()
        }
        for road in session.roadPlan?.roads ?? [] {
            let from = Double(road.heights.first ?? 0), to = Double(road.heights.last ?? 0)
            guard let path = view.road(road.line, from: from, to: to, heights: road.heights) else { continue }
            OrbitRoadOverlay.drawRoad(path, in: ctx, view: view, width: CGFloat(road.width),
                                      oneWay: road.oneWay, allowed: !failed)
        }
        ctx.saveGState()
        ctx.concatenate(ground)
        session.roadPlan?.drawBuildingEffects(in: ctx, zoom: zoom)
        ctx.restoreGState()
        if let pin = session.roadPlan?.anchor ?? session.roadPin {
            let p = view.point(CGPoint(x: CGFloat(pin.x), y: CGFloat(pin.y)), level: Double(pin.level))
            ctx.saveGState()
            ctx.translateBy(x: 0, y: -Double(pin.level) * view.levelHeight * cos(camera.elevation) * zoom)
            ctx.concatenate(ground)
            pin.highlightKerb(in: ctx, zoom: zoom)
            ctx.restoreGState()
            MapHighlight.ring(ctx, at: p, radius: 8, color: color, zoom: 1)
        }
    }
}
#endif
