import CoreGraphics
import Foundation

// Keep the view and the two levels fixed for the duration of a stroke.
struct OrbitRoadInput {
    let camera: OrbitCamera
    let center: CGPoint
    let map: MapPaths
    let options: RoadOptions
    let paired: Bool

    private var levelHeight: Double { Double(map.snapshot.orbit?.levelHeight ?? 5) }
    private var height: Double { Double(options.level) * levelHeight }

    func begin(_ screen: CGPoint) -> Stroke {
        let world = camera.world(screen, height: height, center: center)
        let pinHeight = Double(options.startLevel) * levelHeight
        let zoom = camera.camera.zoom
        let projection = Stroke.Projection(
            worldOrigin: world, screenOrigin: screen,
            projectPin: { [camera, center] in camera.project($0, height: pinHeight, center: center) },
            areaScale: zoom * zoom * sin(camera.elevation),
            levelRise: levelHeight * zoom * cos(camera.elevation))
        return Stroke(target(world, at: screen), zoom: zoom, projection: projection)
    }

    func move(_ stroke: inout Stroke, to screen: CGPoint) {
        let world = camera.world(screen, height: height, center: center)
        stroke.move(world, screen: screen, target: target(world, at: screen))
    }

    // Help with the visible end rings without widening Rust's search for
    // streets, junctions or guides. A paired highway needs its median.
    private func target(_ world: CGPoint, at screen: CGPoint) -> CGPoint {
        guard options.assisted, !paired else { return world }
        var best: (point: CGPoint, distance: CGFloat)?
        for end in map.ends where end.level == options.level {
            let point = end.point
            guard hypot(point.x - world.x, point.y - world.y) <= 36 else { continue }
            let ring = camera.project(point, height: height, center: center)
            let distance = hypot(ring.x - screen.x, ring.y - screen.y)
            guard distance <= 16 else { continue }
            if let best, best.distance <= distance { continue }
            best = (point, distance)
        }
        guard let best else { return world }

        // Leave a direct hit on a street to Rust. A ramp can only be
        // joined at its ends, so its slope must not mask a nearby ring.
        let levels = map.snapshot.levels
        for (i, road) in map.roads.enumerated() where road.bounds.contains(world) {
            guard levels[2 * i] == options.level, levels[2 * i + 1] == options.level else { continue }
            let pavement = road.path.copy(strokingWithWidth: road.width, lineCap: .butt,
                                          lineJoin: .round, miterLimit: 1)
            if pavement.contains(world) { return world }
        }
        return best.point
    }
}
