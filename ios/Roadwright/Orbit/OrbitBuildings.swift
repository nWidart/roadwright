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

    private static func cross(_ a: Vertex, _ b: Vertex) -> Double {
        a.x * b.y - a.y * b.x
    }

    // List the corners counterclockwise in world space. A wall facing
    // away from the player reverses its winding after projection.
    private func faces(_ building: OrbitMesh.Building, visit: ([Vertex], Bool) -> Void) {
        let base = OrbitMesh.rectangle(building.center, building.half, building.across).map(project)
        let up = project(OrbitMesh.Point(0, 0, building.height))
        let top = base.map { $0 + up }
        func face(_ vertices: [Vertex], roof: Bool = false) {
            if Self.cross(vertices[1] - vertices[0], vertices[2] - vertices[0]) > 0 {
                visit(vertices, roof)
            }
        }
        for i in base.indices {
            let j = (i + 1) % base.count
            face([base[i], base[j], top[j], top[i]])
        }
        if let peak = building.peak {
            let a = project(peak + building.across), b = project(peak - building.across)
            face([top[0], top[1], a])
            face([top[2], top[3], b])
            face([top[0], a, b, top[3]], roof: true)
            face([top[1], top[2], b, a], roof: true)
        } else {
            face(top, roof: true)
        }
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
            guard let building = OrbitMesh.Building(plot) else { continue }
            view.faces(building) { face, _ in
                let a = face[0], delta = touch - a
                for i in 2..<face.count {
                    let b = face[i - 1] - a, c = face[i] - a
                    let area = cross(b, c)
                    guard area > 0 else { continue }
                    let u = cross(delta, c) / area, v = cross(b, delta) / area
                    // Metal stores the corners as Floats. Allow for rounding at a shared edge.
                    let tolerance = 0.00001
                    guard u >= -tolerance, v >= -tolerance, u + v <= 1 + tolerance else { continue }
                    let height = a.z + b.z * u + c.z * v
                    if height > (best?.height ?? -.infinity) {
                        best = (CGPoint(x: CGFloat(plot.x), y: CGFloat(plot.y)), height)
                    }
                }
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

private extension OrbitMesh.Building {
    init?(_ plot: Plot) {
        self.init(plot.x, plot.y, facing: plot.facing, model: Int(plot.model), width: plot.width, depth: plot.depth)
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
        guard let building = OrbitMesh.Building(plot) else { return }
        let ink = paint(0x2b3350)
        func polygon(_ points: [Vertex], alpha: CGFloat, width: CGFloat) {
            ctx.addLines(between: points.map { CGPoint(x: $0.x, y: $0.y) })
            ctx.closePath()
            ctx.setFillColor(color.withAlphaComponent(alpha).cgColor)
            ctx.setLineWidth(width / zoom)
            ctx.setStrokeColor(ink.cgColor)
            ctx.drawPath(using: .fillStroke)
        }

        let lot = OrbitMesh.rectangle(building.p, building.front, building.side).map(project)
        polygon(lot, alpha: 0.22, width: 4)
        ctx.addLines(between: lot.map { CGPoint(x: $0.x, y: $0.y) })
        ctx.closePath()
        ctx.setLineWidth(2.5 / zoom)
        ctx.setStrokeColor(color.cgColor)
        ctx.strokePath()

        // Mark the entrance so the player can check which street the lot faces.
        let door = project(building.center + building.half)
        let street = project(building.p + building.front)
        ctx.setStrokeColor(UIColor.white.cgColor)
        ctx.setLineWidth(max(2 / zoom, 2.5))
        ctx.strokeLineSegments(between: [CGPoint(x: door.x, y: door.y), CGPoint(x: street.x, y: street.y)])
        faces(building) { face, roof in
            polygon(face, alpha: roof ? 0.8 : 0.48, width: 1.25)
        }
    }
}
#endif
