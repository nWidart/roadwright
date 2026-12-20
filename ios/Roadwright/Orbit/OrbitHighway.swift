import CoreGraphics
import Foundation

enum OrbitHighway {
    // Rank the visible segments in screen points. A fraction along a projected
    // segment is the same fraction along its road in the orthographic view.
    private struct Pick {
        let screen: CGPoint
        let view: OrbitRoadProjection
        var distance: CGFloat = .infinity
        var level = -1
        var hit: (point: CGPoint, road: UInt32)?

        mutating func consider(_ a: CGPoint, _ b: CGPoint, level: Int, road: UInt32) {
            let start = view.point(a, level: Double(level))
            let end = view.point(b, level: Double(level))
            let dx = end.x - start.x, dy = end.y - start.y
            let x = screen.x - start.x, y = screen.y - start.y
            let lengthSquared = dx * dx + dy * dy
            let t = lengthSquared == 0 ? 0 : min(1, max(0, (x * dx + y * dy) / lengthSquared))
            let gap = hypot(x - t * dx, y - t * dy)
            // Where two decks overlap, the higher kerb is in front.
            guard gap <= 16,
                  gap < distance - 0.0001 || (abs(gap - distance) <= 0.0001 && level > self.level) else { return }
            let point = CGPoint(x: a.x + t * (b.x - a.x), y: a.y + t * (b.y - a.y))
            let touch = view.camera.world(screen, height: Double(level) * view.levelHeight, center: view.center)
            guard hypot(touch.x - point.x, touch.y - point.y) <= 36 else { return }
            distance = gap
            self.level = level
            hit = (point, road)
        }
    }

    static func rampPick(_ screen: CGPoint, camera: OrbitCamera, center: CGPoint,
                         map: MapPaths) -> (point: CGPoint, road: UInt32)? {
        guard let orbit = map.snapshot.orbit else { return nil }
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(orbit.levelHeight))
        var pick = Pick(screen: screen, view: view)
        for edge in map.snapshot.rampKerbs {
            for i in stride(from: 2, to: edge.points.count, by: 2) {
                let a = edge.points.point(i - 2), b = edge.points.point(i)
                if a != b { pick.consider(a, b, level: Int(edge.level), road: edge.road) }
            }
        }
        return pick.hit
    }

    static func rampEnd(_ screen: CGPoint, camera: OrbitCamera, center: CGPoint, map: MapPaths) -> CGPoint {
        let ground = camera.world(screen, center: center)
        guard let orbit = map.snapshot.orbit else { return ground }
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(orbit.levelHeight))
        var pick = Pick(screen: screen, view: view)
        let top = camera.world(screen, height: Double(map.decks.count - 1) * view.levelHeight, center: center)
        let search = CGRect(origin: ground, size: .zero).union(CGRect(origin: top, size: .zero))
            .insetBy(dx: -36, dy: -36)
        let data = map.snapshot.roads, levels = map.snapshot.levels
        var offset = 0
        for (index, road) in map.roads.enumerated() {
            let start = offset + 3
            offset = start + 2 * Int(data[offset])
            guard road.bounds.intersects(search) else { continue }
            let from = Int(levels[index * 2]), to = Int(levels[index * 2 + 1])
            // Rust only accepts a new branch at a node or on a level road.
            if from != to {
                let a = data.point(start), b = data.point(offset - 2)
                pick.consider(a, a, level: from, road: UInt32(index))
                pick.consider(b, b, level: to, road: UInt32(index))
            } else {
                for i in stride(from: start + 2, to: offset, by: 2) {
                    pick.consider(data.point(i - 2), data.point(i), level: from, road: UInt32(index))
                }
            }
        }
        return pick.hit?.point ?? ground
    }

    // Draw the existing layout shapes in metres. This also foreshortens
    // road widths and turns the roundabout into the correct ellipse.
    static func ground(camera: OrbitCamera, center: CGPoint) -> CGAffineTransform {
        let origin = camera.project(.zero, center: center)
        let x = camera.project(CGPoint(x: 1, y: 0), center: center)
        let y = camera.project(CGPoint(x: 0, y: 1), center: center)
        return CGAffineTransform(a: x.x - origin.x, b: x.y - origin.y, c: y.x - origin.x,
                                 d: y.y - origin.y, tx: origin.x, ty: origin.y)
    }

    static func lifted(_ draft: LayoutPreview, camera: OrbitCamera, center: CGPoint,
                       levelHeight: Double) -> LayoutPreview {
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: levelHeight)
        // Shift only raised pieces to where the ground transform will draw
        // them at their actual heights. Keep the planner's preview immutable.
        func coordinates(_ screen: CGPoint) -> [Float] {
            let p = camera.world(screen, center: center)
            return [Float(p.x), Float(p.y)]
        }
        var result = draft
        for (index, arm) in draft.roads.enumerated() where arm.raised {
            guard let road = view.road(arm.points, from: Double(arm.fromLevel), to: Double(arm.toLevel)) else {
                continue
            }
            result.roads[index].points = road.points.flatMap(coordinates)
            for i in stride(from: 0, to: draft.conflicts.count, by: 3) where Int(draft.conflicts[i + 2]) == index {
                let p = draft.conflicts.point(i)
                let mark = view.point(p, level: view.level(at: p, roads: [road]))
                result.conflicts.replaceSubrange(i...i + 1, with: coordinates(mark))
            }
        }
        return result
    }
}

#if ORBIT_EXPLORATION && canImport(UIKit)
import UIKit

extension OrbitHighway {
    @MainActor
    static func draw(in ctx: CGContext, session: Session, camera: OrbitCamera, center: CGPoint) {
        guard let map = session.map?.snapshot, let orbit = map.orbit else { return }
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(orbit.levelHeight))
        let art = MapArtwork()
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.setLineCap(.round)
        ctx.setLineJoin(.round)
        if session.layoutRequest != nil {
            let layout = session.layout
            if let draft = layout.preview {
                let plan = lifted(draft, camera: camera, center: center, levelHeight: view.levelHeight)
                ctx.saveGState()
                ctx.concatenate(ground(camera: camera, center: center))
                LayoutMap.draw(plan, in: ctx, zoom: camera.camera.zoom) {
                    art.direction(ctx, $0, zoom: camera.camera.zoom)
                }
                ctx.restoreGState()
            }
            if let site = layout.site {
                let point = layout.preview?.ring.map { CGPoint(x: CGFloat($0.x), y: CGFloat($0.y)) } ?? site.point
                let color = paint(layout.preview?.allowed == true ? 0xffd84d : 0xde4946)
                MapHighlight.ring(ctx, at: view.point(point, level: 0), radius: 7, color: color, zoom: 1)
            }
            return
        }
        guard session.bar == .street, session.roadMode.ramp else { return }
        for edge in map.rampKerbs {
            let level = Double(edge.level)
            let points = view.line(edge.points, from: level, to: level)
            guard points.count >= 2 else { continue }
            let path = CGMutablePath()
            path.addLines(between: points)
            guard path.boundingBox.intersects(ctx.boundingBoxOfClipPath.insetBy(dx: -8, dy: -8)) else { continue }
            art.stroke(ctx, path, paint(0x2b3350), 6)
            art.stroke(ctx, path, paint(0x44dbad), 4)
            let line = points.flatMap { [Float($0.x), Float($0.y)] }
            if let arrow = RoadArrow(line, offset: 0, count: points.count) {
                art.direction(ctx, arrow, zoom: 1)
            }
        }
        let allowed = !session.roadRefused && session.preview?.allowed != false
        if let draft = session.preview {
            OrbitRoadOverlay.drawDraft(draft, in: ctx, view: view, width: CGFloat(session.road.width),
                                       laneWidth: CGFloat(map.laneWidth), oneWay: true, paired: false, allowed: allowed)
        }
        if let site = session.ramp.site {
            let point = view.point(site.point, level: Double(site.level))
            MapHighlight.ring(ctx, at: point, radius: 9, color: paint(allowed ? 0xffd84d : 0xde4946), zoom: 1)
        }
    }
}
#endif
