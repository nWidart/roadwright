import CoreGraphics
import Foundation

extension OrbitCamera {
    func revealing(_ screen: CGPoint, above sheet: CGRect, center: CGPoint) -> Self {
        let margin = sheet.insetBy(dx: -24, dy: -24)
        guard margin.contains(screen) else { return self }
        var target = screen
        if margin.minX > 0 && screen.x - margin.minX < screen.y - margin.minY {
            target.x = margin.minX
        } else {
            target.y = margin.minY
        }
        var next = self
        next.transform(from: screen, to: target, center: center, scale: 1, rotation: 0, tilt: 0)
        return next
    }
}

extension OrbitVehicle {
    // Match carVertex, including the rear bumper where a ramp meets level ground.
    private var rise: Double { body.z > 6 ? 2.8 : 1.5 }
    private var rear: Double { max(0, Double(pose.z - body.z * pose.w)) }
    var anchor: (point: CGPoint, height: Double) {
        let point = CGPoint(x: Double(pose.x - body.x * body.z / 2), y: Double(pose.y - body.y * body.z / 2))
        return (point, (Double(pose.z) + rear) / 2 + 0.18 + rise)
    }

    // Clip the viewing ray to the six planes of the sloping box.
    func hit(ground: CGPoint, step: CGVector) -> Double? {
        let dx = ground.x - Double(pose.x), dy = ground.y - Double(pose.y)
        let c = Double(body.x), s = Double(body.y)
        let along = c * dx + s * dy, forward = c * step.dx + s * step.dy
        let length = Double(body.z), half = Double(body.w) / 2
        let slope = (Double(pose.z) - rear) / length
        var low = 0.0, high = Double.infinity
        func clip(_ start: Double, _ delta: Double, _ from: Double, _ to: Double) -> Bool {
            if abs(delta) < 1e-9 { return start >= from && start <= to }
            let a = (from - start) / delta, b = (to - start) / delta
            low = max(low, min(a, b))
            high = min(high, max(a, b))
            return low <= high
        }
        guard clip(along, forward, -length, 0),
              clip(c * dy - s * dx, c * step.dy - s * step.dx, -half, half),
              clip(-Double(pose.z) - 0.18 - along * slope, 1 - forward * slope, 0, rise)
        else { return nil }
        return high
    }
}

struct OrbitInspection {
    let camera: OrbitCamera
    let center: CGPoint
    let map: MapPaths

    var basis: CGAffineTransform {
        let c = cos(camera.angle), s = sin(camera.angle), squash = sin(camera.elevation)
        return CGAffineTransform(a: c, b: s * squash, c: -s, d: c * squash, tx: 0, ty: 0)
    }

    var levelOffset: CGVector {
        let distance = -projection.levelHeight / tan(camera.elevation)
        return CGVector(dx: sin(camera.angle) * distance, dy: cos(camera.angle) * distance)
    }

    func roof(_ point: CGPoint) -> CGPoint {
        for (plot, bounds) in map.lots where bounds.contains(point) &&
            plot.x == Float(point.x) && plot.y == Float(point.y) {
            guard let building = OrbitMesh.Building(plot) else { break }
            let top = building.peak ?? (building.center + SIMD3(0, 0, building.height))
            return camera.project(CGPoint(x: Double(top.x), y: Double(top.y)), height: Double(top.z), center: center)
        }
        return camera.project(point, center: center)
    }

    func position(_ detail: InspectionDetail, status: Status, blend: CGFloat) -> CGPoint? {
        if let row = detail.frame.vehicle, let car = status.orbitVehicle(row: Int(row), blend: blend) {
            let anchor = car.anchor
            return camera.project(anchor.point, height: anchor.height, center: center)
        }
        return detail.position(in: status, blend: blend).map(roof)
    }

    var projection: OrbitRoadProjection {
        OrbitRoadProjection(camera: camera, center: center, levelHeight: Double(map.snapshot.orbit?.levelHeight ?? 0))
    }

    func roadPoint(_ point: CGPoint, frame: InspectionFrame) -> CGPoint {
        let view = projection
        guard let road = view.road(frame.route, from: 0, to: 0, heights: frame.routeLevels) else {
            return camera.project(point, center: center)
        }
        return view.point(point, level: view.level(at: point, roads: [road]))
    }

    func pick(_ screen: CGPoint, status: Status, blend: CGFloat) -> InspectionRequest {
        let ground = camera.world(screen, center: center)
        let reach = Double(Stroke(ground, zoom: camera.camera.zoom).inspectionReach)
        let roads = OrbitRoadChanges(camera: camera, center: center, map: map, mode: nil)
        let road = roads.pick(screen, reach: reach * camera.camera.zoom)
        let building = OrbitBuildings.hit(screen, camera: camera, center: center, map: map)
        var height = road.height ?? -.infinity
        var pick: InspectionRequest = road.road == .max ? .clear
            : .road(road: road.road, x: Float(road.point.x), y: Float(road.point.y))
        if let building, building.height >= height {
            height = building.height
            pick = .building(x: Float(building.point.x), y: Float(building.point.y))
        }
        let step = CGVector(dx: sin(camera.angle) / tan(camera.elevation),
                            dy: cos(camera.angle) / tan(camera.elevation))
        var nearest = min(22, reach * camera.camera.zoom)
        var nearby: VehicleTarget?
        for (row, target) in status.targets.enumerated() {
            guard let vehicle = status.orbitVehicle(row: row, blend: blend) else { continue }
            let anchor = vehicle.anchor
            let point = camera.project(anchor.point, height: anchor.height, center: center)
            let gap = hypot(point.x - screen.x, point.y - screen.y)
            guard gap <= max(nearest, 9 * camera.camera.zoom) else { continue }
            if let z = vehicle.hit(ground: ground, step: step), z >= height {
                height = z
                pick = .vehicle(target: target)
            } else if gap <= nearest && anchor.height > height {
                nearest = gap
                nearby = target
            }
        }
        if case .vehicle = pick { return pick }
        if case .building = pick { return pick }
        if let nearby { return .vehicle(target: nearby) }
        return pick
    }
}
