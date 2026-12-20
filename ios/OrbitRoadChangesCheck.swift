import Foundation

func checkOrbitRoadChanges(_ source: TownMap) {
    var town = source
    town.orbit!.levelHeight = 7
    town.orbit!.roadIds = [4, 19, 28]
    town.orbit!.roadHeights = []
    town.roads = [2, 20, 7, 0, 0, 100, 0,
                  2, 20, 7, 0, 0, 100, 0,
                  2, 20, 7, 100, 0, 200, 0]
    town.levels = Data([0, 0, 2, 2, 2, 0])
    town.oneWay = [false, false, false]
    let map = MapPaths(town)
    let center = CGPoint(x: 172, y: 318)
    for angle in [0.0, .pi / 4, .pi / 2, .pi] {
        let camera = OrbitCamera(camera: Camera(x: 40, y: 10, zoom: 4), angle: angle, elevation: 0.44)
        func screen(_ x: Double, _ height: Double, _ y: Double = 0) -> CGPoint {
            camera.project(CGPoint(x: x, y: y), height: height, center: center)
        }
        let remove = OrbitRoadChanges(camera: camera, center: center, map: map, mode: nil)
        var stroke = remove.begin(screen(50, 14))
        precondition(stroke.orbitRoad == 19 && stroke.orbitHeight == 14)
        precondition(abs(stroke.point.x - 50) < 0.001 && abs(stroke.point.y) < 0.001)
        remove.move(&stroke, to: screen(150, 7))
        precondition(stroke.orbitRoad == 28 && abs(stroke.orbitHeight! - 7) < 0.001)
        remove.move(&stroke, to: screen(500, 0))
        precondition(stroke.orbitRoad == UInt32.max && stroke.orbitHeight == nil)

        let upgrade = OrbitRoadChanges(camera: camera, center: center, map: map, mode: .upgrade)
        var drag = upgrade.begin(screen(35, 14, -2))
        upgrade.move(&drag, to: screen(70, 14, -2))
        precondition(drag.dragged && drag.point.y < 0 && drag.orbitTrace == [19, 19])
        guard case .projected(_, let path, let roads) = drag.orbitEdit(.upgrade, pin: nil) else {
            preconditionFailure("An upgrade must keep the deck picked at every sample")
        }
        precondition(path.count == 4 && roads == [19, 19])
        if angle == 0 {
            // Cross from the upper deck to its ramp during a long drag.
            // Dropping samples must keep each remaining point with its own road.
            var long = upgrade.begin(screen(10, 14))
            for i in 1...400 {
                let x = 10 + Double(i) * 0.45
                upgrade.move(&long, to: screen(x, min(14, (200 - x) * 0.14)))
            }
            upgrade.move(&long, to: screen(190, 1.4))
            precondition(long.orbitTrace.count == long.trace.count + 1)
            for (p, id) in zip(long.trace, long.orbitTrace.dropFirst()) where abs(p.x - 100) > 4 {
                precondition(id == (p.x < 100 ? 19 : 28))
            }
            precondition(remove.begin(screen(50, 0)).orbitRoad == 4)
            let near = remove.begin(screen(50, 0, 7))
            precondition(near.orbitRoad == 4 && near.orbitHeight == nil)
        }
    }
}
