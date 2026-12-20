import Foundation
import simd

func checkOrbit(_ game: Game) {
    checkOrbitCamera()
    precondition(game.map().orbit == nil)
    game.enableOrbit()
    let map = game.map()
    precondition(map.orbit != nil)
    checkOrbitMesh(map)
    checkOrbitRoadOverlay()
    checkOrbitRoadInput(map)
    checkOrbitHighway(map)
    checkOrbitRoadChanges(map)
    checkOrbitBuildings(map)
    checkOrbitAreas()
    checkOrbitDepth(map)

    let camera = OrbitCamera(camera: Camera(x: 53, y: -70, zoom: 2))
    let size = CGSize(width: 393, height: 852)
    let center = CGPoint(x: size.width / 2, y: size.height / 2)
    for angle in [0.0, .pi / 4, .pi, 3 * .pi / 2, 2 * .pi] {
        var turned = camera
        turned.angle = angle
        for elevation in [0.44, camera.elevation, 1.25] {
            turned.elevation = elevation
            let uniforms = OrbitUniforms(turned, size: size)
            for height in [0.0, 5, 10, 32] {
                let projected = turned.project(CGPoint(x: -10, y: 80), height: height, center: center)
                let clip = uniforms.transform * SIMD4<Float>(-10, 80, Float(height), 1)
                precondition(abs((Double(clip.x) + 1) * center.x - projected.x) < 0.001)
                precondition(abs((1 - Double(clip.y)) * center.y - projected.y) < 0.001)
            }
        }
    }

    let mesh = OrbitMesh(map)
    let id = map.orbit!.parkingPlots[0]
    var parking = OrbitParking(bays: mesh.parking)
    parking.update([id, 1, id, 2, id, 3, id, 4], tick: 0)
    precondition(parking.cars.count == 3)
    let second = parking.cars.first { $0.tint == OrbitMesh.rgb(0xffd43b) }!
    parking.update([id, 2], tick: 1)
    precondition(parking.cars.count == 1 && parking.cars[0].pose == second.pose)
    parking.update([], tick: 2)
    precondition(parking.cars.isEmpty)

    var frame = game.advance(steps: 0)
    checkOrbitInspection(map, frame, game)
    frame.positions = [10, 20, 0, 0, 3]
    frame.motion = [0, 20, 0, 4, 0]
    frame.orbit = [0, 5, 0.125]
    var groups = OrbitVehicle.models.map { _ in [OrbitVehicle]() }
    var instances: [OrbitVehicle] { groups.flatMap { $0 } }
    frame.orbitVehicles(blend: 0.5, into: &groups)
    precondition(groups.map(\.count) == [0, 0, 0, 1])
    precondition(instances[0].pose == SIMD4(6, 20, 2.5, 0.125))
    precondition(instances[0].heading == SIMD2(1, 0) && instances[0].kind == 3)
    for (kind, length, width, paint) in [(0, 4.5, 1.9, 0xff9f43), (1, 6.5, 2.15, 0xe8f4f8),
                                         (2, 10.5, 2.35, 0xd96b43)] {
        var sample = frame
        sample.positions = [10, 20, 0, 1, Float(kind)]
        sample.orbitVehicles(blend: 1, into: &groups)
        precondition(groups[kind].count == 1 && instances.count == 1)
        let model = OrbitVehicle.models[instances[0].kind]
        precondition(model.length == Float(length) && model.width == Float(width))
        precondition(instances[0].heading == SIMD2(1, 0))
        precondition(instances[0].tint == OrbitMesh.rgb(paint))
    }
    let far = OrbitCamera(camera: Camera(x: 1000, y: 0, zoom: 4))
    frame.orbitVehicles(blend: 1, visible: OrbitUniforms(far, size: size), into: &groups)
    precondition(instances.isEmpty)
    // Keep a bus whose nose has just left the screen.
    let edge = OrbitCamera(camera: Camera(x: -42, y: 20, zoom: 4), angle: 0)
    frame.orbitVehicles(blend: 1, visible: OrbitUniforms(edge, size: size), into: &groups)
    precondition(instances.count == 1 && instances[0].pose == SIMD4(10, 20, 5, 0.125))
    frame.orbit = []
    frame.orbitVehicles(blend: 1, into: &groups)
    precondition(instances.isEmpty)

    let suite = "orbit-\(UUID().uuidString)"
    let defaults = UserDefaults(suiteName: suite)!
    defer { defaults.removePersistentDomain(forName: suite) }
    let owner = UUID()
    var choice = OrbitChoice.load(owner: owner, defaults: defaults)
    precondition(choice.enabled)
    choice.enabled = false
    choice.angle = 7 * .pi
    choice.elevation = 0.9
    choice.save(owner: owner, defaults: defaults)
    let saved = OrbitChoice.load(owner: owner, defaults: defaults)
    precondition(!saved.enabled && abs(saved.angle - .pi) < 0.00001 && saved.elevation == 0.9)
    precondition(OrbitChoice.load(owner: nil, defaults: defaults).enabled)
    precondition(OrbitChoice.load(owner: UUID(), defaults: defaults).enabled)
}
