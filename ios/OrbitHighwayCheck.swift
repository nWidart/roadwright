import Foundation

func checkOrbitHighway(_ map: TownMap) {
    var town = map
    town.orbit!.levelHeight = 7
    town.rampKerbs = [
        RampKerb(road: 42, level: 2, points: [0, 0, 0, 0, 80, 0, 80, 40]),
        RampKerb(road: 15, level: 0, points: [0, 0, 80, 0]),
    ]
    town.roads = [2, 20, 7, 0, 0, 80, 0, 2, 20, 7, 80, 0, 200, 0]
    town.levels = Data([2, 2, 2, 1])
    town.oneWay = [true, true]
    let paths = MapPaths(town)
    let center = CGPoint(x: 192, y: 409)
    func near(_ a: CGPoint, _ b: CGPoint) {
        precondition(hypot(a.x - b.x, a.y - b.y) < 0.001)
    }

    for angle in [0.0, .pi / 4, .pi / 2, .pi, 3 * .pi / 2] {
        let camera = OrbitCamera(camera: Camera(x: 45, y: -8, zoom: 3), angle: angle, elevation: 0.44)
        func screen(_ x: Double, _ y: Double, _ height: Double) -> CGPoint {
            camera.project(CGPoint(x: x, y: y), height: height, center: center)
        }
        func end(_ p: CGPoint) -> CGPoint {
            OrbitHighway.rampEnd(p, camera: camera, center: center, map: paths)
        }
        // The two kerbs overlap looking along the road. The upper one is visible.
        let hit = OrbitHighway.rampPick(screen(35, 0, 14), camera: camera, center: center, map: paths)!
        precondition(hit.road == 42)
        near(hit.point, CGPoint(x: 35, y: 0))
        let site = RampSite.nearest(Stroke(hit.point, zoom: 3), on: town.rampKerbs, road: hit.road)!
        precondition(site.level == 2 && site.direction == CGPoint(x: 1, y: 0))
        near(end(screen(35, 0, 14)), hit.point)
        near(end(screen(200, 0, 7)), CGPoint(x: 200, y: 0))
        // Only the endpoints of a slope may take a ramp.
        let slope = screen(140, 0, 10.5)
        near(end(slope), camera.world(slope, center: center))
        near(end(screen(-90, -70, 0)), CGPoint(x: -90, y: -70))

        // The blocked part of a descending interchange arm follows its height.
        let arm = LayoutRoad(points: [0, 0, 30, 0, 30, 90], width: 7, oneWay: true,
                             raised: true, fromLevel: 1, toLevel: 0)
        let street = LayoutRoad(points: [0, 30, 60, 30], width: 7, oneWay: false,
                                raised: false, fromLevel: 0, toLevel: 0)
        let draft = LayoutPreview(conflicts: [30, 30, 1, 30, 30, 0], aligned: false, id: 1, allowed: false,
                                  note: "", cost: 0, ring: nil, roads: [street, arm], lanes: [], meets: [])
        let transform = OrbitHighway.ground(camera: camera, center: center)
        let lifted = OrbitHighway.lifted(draft, camera: camera, center: center, levelHeight: 7)
        let points = lifted.roads[1].points
        near(points.point(0).applying(transform), screen(0, 0, 7))
        near(points.point(2).applying(transform), screen(30, 0, 5.25))
        near(points.point(4).applying(transform), screen(30, 90, 0))
        near(lifted.conflicts.point(0).applying(transform), screen(30, 30, 3.5))
        near(lifted.conflicts.point(3).applying(transform), screen(30, 30, 0))
        precondition(!lifted.allowed && lifted.conflicts[2] == 1 && lifted.roads[1].oneWay)
        precondition(lifted.roads[0] == street && draft.roads[1] == arm)
    }

    let camera = OrbitCamera(camera: Camera(x: 30, y: 0, zoom: 2), angle: 0, elevation: 0.44)
    func pick(_ dx: Double, _ dy: Double) -> UInt32? {
        OrbitHighway.rampPick(CGPoint(x: center.x + dx, y: center.y + dy),
                              camera: camera, center: center, map: paths)?.road
    }
    precondition(pick(0, 0) == 15 && pick(0, 15) == 15 && pick(0, 17) == nil)
    precondition(pick(100, -8) == 42)
    let close = OrbitCamera(camera: Camera(x: 30, y: 0, zoom: 8), angle: 0)
    precondition(OrbitHighway.rampPick(CGPoint(x: center.x, y: center.y + 17),
                                       camera: close, center: center, map: paths) == nil)
    let far = OrbitCamera(camera: Camera(x: 30, y: 0, zoom: 0.03), angle: 0)
    precondition(OrbitHighway.rampPick(CGPoint(x: center.x, y: center.y + 2),
                                       camera: far, center: center, map: paths) == nil)
}
