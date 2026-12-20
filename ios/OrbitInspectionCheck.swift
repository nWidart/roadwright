import CoreGraphics
import Foundation

func checkOrbitInspection(_ source: TownMap, _ status: Status, _ game: Game) {
    var town = source
    town.orbit!.levelHeight = 7
    town.orbit!.roadIds = [4, 19]
    town.orbit!.roadHeights = [0, 0, 2, 2]
    town.roads = [2, 20, 7, 0, 0, 100, 0, 2, 20, 7, 0, 0, 100, 0]
    town.levels = Data([0, 0, 2, 2])
    town.oneWay = [false, false]
    town.buildings = [140, 50, 0, 8, 20, 20]
    let map = MapPaths(town)
    let center = CGPoint(x: 186, y: 380)
    var frame = status
    frame.positions = [65, 0, 0, 0, 3]
    frame.motion = [45, 0, 0, 0, 0]
    frame.targets = [.bus(line: 9, index: 2)]
    frame.orbit = [12, 16, 0.1]
    for angle in [0.0, .pi / 4, .pi / 2, .pi, 3 * .pi / 2] {
        let camera = OrbitCamera(camera: Camera(x: 50, y: 0, zoom: 5), angle: angle, elevation: 0.44)
        let view = OrbitInspection(camera: camera, center: center, map: map)
        func screen(_ x: Double, _ y: Double, _ h: Double) -> CGPoint {
            camera.project(CGPoint(x: x, y: y), height: h, center: center)
        }
        let path = CGMutablePath()
        path.addLines(between: [.zero, CGPoint(x: 100, y: 0)])
        let lane = OverlayGeometry.Line(width: 3, path: path, heights: [0, 2])
        let lifted = lane.lifted(by: view.levelOffset)
        let ground = OrbitHighway.ground(camera: camera, center: center)
        let end = lifted.path.currentPoint.applying(ground)
        let expected = screen(100, 0, 14)
        precondition(hypot(end.x - expected.x, end.y - expected.y) < 0.001)
        precondition(lane.path.currentPoint == CGPoint(x: 100, y: 0))
        var roads = TrafficOverlay(game: game, layer: .congestion, map: map, previous: nil, filter: 0, size: 0)
        roads.selected = 0
        let focus = roads.findNext(in: CGSize(width: 350, height: 600), zoom: 5,
                                   basis: view.basis, lift: view.levelOffset)!
        let focused = OrbitCamera(camera: focus, angle: angle, elevation: camera.elevation)
        let match = focused.project(CGPoint(x: 50, y: 0), height: 14, center: center)
        precondition(hypot(match.x - center.x, match.y - center.y) < 0.001)
        let box = CGRect(x: 0, y: 0, width: 40, height: 900)
        let fit = TrafficOverlay.fit(box, in: CGSize(width: 350, height: 600), basis: view.basis)
        let rotated = box.applying(view.basis)
        precondition(rotated.width * fit.zoom <= 350 && rotated.height * fit.zoom <= 600)
        let roof = view.roof(CGPoint(x: 140, y: 50))
        let hit = OrbitBuildings.hit(roof, camera: camera, center: center, map: map)
        precondition((hit?.height ?? 0) > 25)
        precondition(view.pick(roof, status: frame, blend: 0.5) == .building(x: 140, y: 50))
        let bus = screen(50, 0, 16.69)
        precondition(view.pick(bus, status: frame, blend: 0.5) == .vehicle(target: frame.targets[0]))
        let here = frame.orbitVehicle(row: 0, blend: 0.5)!.anchor
        precondition(abs(here.height - 16.69) < 0.001 && here.point == CGPoint(x: 50, y: 0))
        // Looking along the street, the taller bus roof brings the
        // 80 m mark within the 22 point touch radius. 85 m stays clear.
        if angle == 3 * .pi / 2 {
            precondition(view.pick(screen(80, 0, 14), status: frame, blend: 1) == .vehicle(target: frame.targets[0]))
        }
        guard case .road(let id, let x, let y) = view.pick(screen(85, 0, 14), status: frame, blend: 1) else {
            preconditionFailure("Missing upper road")
        }
        precondition(id == 19 && abs(x - 85) < 0.001 && abs(y) < 0.001)
        let sheet = CGRect(x: 8, y: 300, width: 356, height: 360)
        let shifted = camera.revealing(bus, above: sheet, center: center)
        let next = shifted.project(here.point, height: here.height, center: center)
        precondition(abs(next.y - 276) < 0.001 && abs(next.x - bus.x) < 0.001)
        precondition(shifted.revealing(next, above: sheet, center: center) == shifted)
        precondition(view.pick(screen(800, 900, 0), status: frame, blend: 1) == .clear)
        if angle == 0 {
            precondition(view.pick(screen(45, 0, 0), status: frame, blend: 1) == .road(road: 4, x: 45, y: 0))
            var hidden = frame
            hidden.orbit = [0, 0, 0]
            // Move the bus under the same screen pixel as the deck.
            let p = camera.world(screen(50, 0, 14), height: 3.19, center: center)
            hidden.positions = [55, Float(p.y), 0, 0, 3]
            guard case .road(19, _, _) = view.pick(screen(50, 0, 14), status: hidden, blend: 1)
            else { preconditionFailure("The deck hides the bus") }
        }
    }
}
