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
    // The anchor sits on the roof above the middle of the vehicle.
    private static let roofs: [Float] = [1.52, 2.52, 3.02, 3.06]

    private func world(_ p: SIMD3<Float>) -> SIMD3<Double> {
        let xy = SIMD2(pose.x, pose.y) + heading * p.x + SIMD2(-heading.y, heading.x) * p.y
        let z = max(0, pose.z + p.x * pose.w) + 0.13 + p.z
        return SIMD3(Double(xy.x), Double(xy.y), Double(z))
    }

    var anchor: (point: CGPoint, height: Double) {
        let top = world(SIMD3(-Self.models[kind].length / 2, 0, Self.roofs[kind]))
        return (CGPoint(x: top.x, y: top.y), top.z)
    }

    func hit(ground: CGPoint, step: CGVector) -> Double? {
        let touch = SIMD3<Double>(ground.x, ground.y, 0)
        let rise = SIMD3<Double>(step.dx, step.dy, 0)
        return OrbitArt.shared?.vehicles[kind].hit(touch) {
            let p = world($0)
            return p - rise * p.z
        }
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
            guard let building = OrbitArt.Building(plot) else { break }
            let top = building.placement.world(building.mesh.roof)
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
