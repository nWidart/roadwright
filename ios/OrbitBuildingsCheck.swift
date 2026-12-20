import Foundation

func checkOrbitBuildings(_ map: TownMap) {
    var town = map
    let center = CGPoint(x: 194, y: 380)
    let office: [Float] = [40, 50, 0, 8, 20, 20]
    town.orbit?.designs = [0, 0]
    town.buildings = office
    let paths = MapPaths(town)
    let ramp = LayoutRoad(points: [10, 20, 40, 20, 40, 110], width: 7, oneWay: true,
                          raised: true, fromLevel: 2, toLevel: 1)
    let street = LayoutRoad(points: [10, 20, 40, 20], width: 7, oneWay: false,
                            raised: false, fromLevel: 0, toLevel: 0)
    let paste = ClipboardPreview(id: 5, allowed: false, note: "Blocked", cost: 0, segments: 2,
                                 buildings: 1, roads: [street, ramp], plots: [paths.lots[0].plot])
    func near(_ a: CGPoint, _ b: CGPoint) {
        precondition(hypot(a.x - b.x, a.y - b.y) < 0.001)
    }
    for angle in [0.0, .pi / 4, .pi / 2, .pi, 3 * .pi / 2] {
        let camera = OrbitCamera(camera: Camera(x: 12, y: 55, zoom: 3), angle: angle, elevation: 0.44)
        func screen(_ x: Double, _ y: Double, _ height: Double) -> CGPoint {
            camera.project(CGPoint(x: x, y: y), height: height, center: center)
        }
        // The highest rooftop equipment sits towards the rear corner.
        let roof = screen(35.888, 53.024, 27)
        let hit = OrbitBuildings.hit(roof, camera: camera, center: center, map: paths)!
        precondition(hit.point == CGPoint(x: 40, y: 50) && abs(hit.height - 27) < 0.001)
        precondition(OrbitBuildings.hit(screen(80, 90, 0), camera: camera, center: center, map: paths) == nil)

        // The elbow is one quarter of the way down, even though it is the middle sample.
        let view = OrbitRoadProjection(camera: camera, center: center, levelHeight: 8)
        let draft = OrbitBuildings.lifted(paste, view: view)
        let transform = OrbitHighway.ground(camera: camera, center: center)
        let line = draft.roads[1].points
        near(line.point(0).applying(transform), screen(10, 20, 16))
        near(line.point(2).applying(transform), screen(40, 20, 14))
        near(line.point(4).applying(transform), screen(40, 110, 8))
        precondition(!draft.allowed && draft.roads[0] == street && draft.roads[1].oneWay)
        precondition(draft.plots == paste.plots && paste.roads[1] == ramp)
    }

    let camera = OrbitCamera(camera: Camera(x: 0, y: 0, zoom: 2), angle: 0, elevation: 0.44)
    func pick(_ x: Double, _ y: Double, _ height: Double) -> (point: CGPoint, height: Double)? {
        let p = camera.project(CGPoint(x: x, y: y), height: height, center: center)
        return OrbitBuildings.hit(p, camera: camera, center: center, map: MapPaths(town))
    }
    // A wall hit needs the height under the finger, not the height of the roof.
    precondition(abs(pick(40, 58.4, 6)!.height - 6) < 0.001)
    precondition(pick(49, 50, 0) == nil) // The empty yard is left to ground picking.

    // A tower in front of a house hides the house, regardless of snapshot order.
    let house: [Float] = [40, 22, 0, 0, 20, 20]
    for plots in [office + house, house + office] {
        town.buildings = plots
        precondition(pick(38.6, 26.8, 8.785)?.point == CGPoint(x: 40, y: 50))
    }
    town.buildings = house
    precondition(abs(pick(38.6, 26.8, 8.785)!.height - 8.785) < 0.001)
    precondition(abs(pick(36.54, 28.5, 9.335)!.height - 9.335) < 0.001)
    town.buildings = [40, 50, .pi / 2, 9, 40, 40]
    precondition(abs(pick(49.6, 56.4, 10.1)!.height - 10.1) < 0.001)
    precondition(pick(40, 50, 0) == nil) // A farm has a much smaller barn than its lot.

    // Averaging the two Float ridge ends can put their midpoint just outside
    // the silhouette of a rotated barn.
    town.buildings = [100, 100, 0.39, 9, 30, 20]
    let rotated = OrbitCamera(camera: camera.camera, angle: .pi / 4, elevation: 0.44)
    let building = OrbitArt.Building(town.plot(at: 0))!
    let peak = building.placement.world(SIMD3(7.68, -15.36, 10.1))
    let point = CGPoint(x: CGFloat(peak.x), y: CGFloat(peak.y))
    let ridge = rotated.project(point, height: 10.1, center: center)
    let barn = OrbitBuildings.hit(ridge, camera: rotated, center: center, map: MapPaths(town))
    precondition(abs((barn?.height ?? 0) - 10.1) < 0.001)
}
