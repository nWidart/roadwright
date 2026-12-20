import CoreGraphics
import Foundation

// Express each visible face in ground coordinates. The map transform then
// draws all the previews together, including the clipboard and reach rings.
struct OrbitBuildings {
    private typealias Vertex = SIMD3<Double>
    private let rise: Vertex

    private init(_ camera: OrbitCamera) {
        rise = Vertex(sin(camera.angle), cos(camera.angle), 0) / tan(camera.elevation)
    }

    private func project(_ point: OrbitMesh.Point) -> Vertex {
        Vertex(point) - rise * Double(point.z)
    }

    // The highest intersection along the ray is closest to the player.
    // Return the plot centre for Rust and the actual contact height for
    // comparing the hit with a bridge deck.
    static func hit(_ screen: CGPoint, camera: OrbitCamera, center: CGPoint,
                    map: MapPaths) -> (point: CGPoint, height: Double)? {
        let view = OrbitBuildings(camera)
        let ground = camera.world(screen, center: center)
        let eye = camera.world(screen, height: 32, center: center)
        let bounds = CGRect(origin: ground, size: .zero).union(CGRect(origin: eye, size: .zero))
            .insetBy(dx: -1, dy: -1)
        let touch = Vertex(ground.x, ground.y, 0)
        var best: (point: CGPoint, height: Double)?
        for (plot, box) in map.lots where box.intersects(bounds) {
            guard let building = OrbitArt.Building(plot) else { continue }
            let height = building.mesh.hit(touch) { view.project(building.placement.world($0)) }
            if let height, height > (best?.height ?? -.infinity) {
                best = (CGPoint(x: CGFloat(plot.x), y: CGFloat(plot.y)), height)
            }
        }
        return best
    }

    static func lifted(_ draft: ClipboardPreview, view: OrbitRoadProjection) -> ClipboardPreview {
        var result = draft
        for (i, road) in draft.roads.enumerated() where road.raised {
            let points = view.line(road.points, from: Double(road.fromLevel), to: Double(road.toLevel))
            result.roads[i].points = points.flatMap { screen -> [Float] in
                let p = view.camera.world(screen, center: view.center)
                return [Float(p.x), Float(p.y)]
            }
        }
        return result
    }
}

#if ORBIT_EXPLORATION && canImport(UIKit)
import UIKit

extension OrbitBuildings {
    @MainActor
    static func draw(in ctx: CGContext, session: Session, camera: OrbitCamera, center: CGPoint) {
        let view = OrbitBuildings(camera)
        let zoom = camera.camera.zoom
        ctx.saveGState()
        defer { ctx.restoreGState() }
        ctx.concatenate(OrbitHighway.ground(camera: camera, center: center))
        ctx.setLineJoin(.round)
        ctx.setLineCap(.round)
        if session.bar == .clipboard {
            var clipboard = session.clipboard
            if let draft = clipboard.preview, let orbit = session.map?.snapshot.orbit {
                let roads = OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(orbit.levelHeight))
                clipboard.preview = lifted(draft, view: roads)
            }
            let art = MapArtwork()
            clipboard.draw(in: ctx, zoom: zoom, arrow: { art.direction(ctx, $0, zoom: zoom) }) {
                view.draw($0, in: ctx, zoom: zoom, color: $1)
            }
            return
        }
        let red = paint(0xf24b44)
        if session.bar == .removeRoad {
            if let target = session.selection ?? session.plotPreview {
                view.draw(target.plot, in: ctx, zoom: zoom, color: red)
            }
            return
        }
        guard let tool = session.buildingTool else { return }
        session.site?.drawInfluences(in: ctx, zoom: zoom)
        if let source = session.selection {
            view.draw(source.plot, in: ctx, zoom: zoom, color: tool == .remove ? red : paint(0xffda4f))
        }
        guard let site = session.site, let plot = site.plot else { return }
        let color = site.allowed ? paint(0x2cc686) : red
        if site.reach > 0 {
            let center = CGPoint(x: CGFloat(plot.x), y: CGFloat(plot.y))
            let radius = CGFloat(site.reach)
            let area = CGRect(origin: center, size: .zero).insetBy(dx: -radius, dy: -radius)
            ctx.setFillColor(color.withAlphaComponent(0.12).cgColor)
            ctx.fillEllipse(in: area)
            ctx.setLineWidth(1.5 / zoom)
            ctx.setStrokeColor(paint(0x2b3350).withAlphaComponent(0.6).cgColor)
            ctx.strokeEllipse(in: area)
        }
        view.draw(plot, in: ctx, zoom: zoom, color: color)
    }

    private func draw(_ plot: Plot, in ctx: CGContext, zoom: CGFloat, color: UIColor) {
        guard let building = OrbitArt.Building(plot) else { return }
        let p = OrbitMesh.Point(plot.x, plot.y, -0.12)
        let axis = OrbitMesh.Point(cos(plot.facing), sin(plot.facing), 0)
        let front = axis * (plot.depth / 2)
        let side = OrbitMesh.Point(-axis.y, axis.x, 0) * (plot.width / 2)
        let lot = OrbitMesh.rectangle(p, front, side).map(project)
        ctx.addLines(between: lot.map { CGPoint(x: $0.x, y: $0.y) })
        ctx.closePath()
        ctx.setFillColor(color.withAlphaComponent(0.22).cgColor)
        ctx.setLineWidth(4 / zoom)
        ctx.setStrokeColor(paint(0x2b3350).cgColor)
        ctx.drawPath(using: .fillStroke)
        ctx.addLines(between: lot.map { CGPoint(x: $0.x, y: $0.y) })
        ctx.closePath()
        ctx.setLineWidth(2.5 / zoom)
        ctx.setStrokeColor(color.cgColor)
        ctx.strokePath()

        // Fill the silhouette once so overlapping triangles stay translucent.
        building.mesh.triangles(project: { project(building.placement.world($0)) }) { a, b, c in
            ctx.move(to: CGPoint(x: a.x, y: a.y))
            ctx.addLine(to: CGPoint(x: b.x, y: b.y))
            ctx.addLine(to: CGPoint(x: c.x, y: c.y))
            ctx.closePath()
        }
        ctx.setFillColor(color.withAlphaComponent(0.65).cgColor)
        ctx.fillPath()
        let door = project(p + front * 0.45), street = project(p + front)
        ctx.setStrokeColor(UIColor.white.cgColor)
        ctx.setLineWidth(max(2 / zoom, 2.5))
        ctx.strokeLineSegments(between: [CGPoint(x: door.x, y: door.y), CGPoint(x: street.x, y: street.y)])
    }
}
#endif
