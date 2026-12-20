import Foundation
import simd

struct OrbitChoice: Equatable, Codable {
    var enabled = true
    var angle = Double.pi / 4
    var elevation = asin(1 / sqrt(3.0))

    private static func key(_ owner: UUID?) -> String {
        "roadwright.orbit." + (owner?.uuidString ?? "guest")
    }

    static func load(owner: UUID?, defaults: UserDefaults = .standard) -> Self {
        guard let data = defaults.data(forKey: key(owner)),
              let value = try? JSONDecoder().decode(Self.self, from: data),
              (0.44...1.25).contains(value.elevation), value.angle.isFinite else { return Self() }
        return value
    }

    func save(owner: UUID?, defaults: UserDefaults = .standard) {
        var next = self
        next.angle = angle.truncatingRemainder(dividingBy: 2 * .pi)
        defaults.set(try? JSONEncoder().encode(next), forKey: Self.key(owner))
    }
}

// Metal's clip space has its origin in the centre and positive Y points up.
// Keep the camera in metres until the last step, especially at close zoom.
struct OrbitUniforms {
    let transform: simd_float4x4
    private let margin: SIMD2<Float>

    init(_ view: OrbitCamera, size: CGSize) {
        let c = Float(cos(view.angle)), s = Float(sin(view.angle))
        let rise = Float(cos(view.elevation)), squash = Float(sin(view.elevation))
        let x = Float(2 * view.camera.zoom / size.width)
        let y = Float(-2 * view.camera.zoom / size.height)
        // Include the longest vehicle behind its front bumper and its roof.
        margin = SIMD2(1 + 16 * x, 1 - 16 * y)
        let u = SIMD4<Float>(x * c, y * s * squash, 0, 0)
        let v = SIMD4<Float>(-x * s, y * c * squash, 0, 0)
        // Along one ray the highest surface is nearest. Metal depth runs from 0 to 1.
        let z = SIMD4<Float>(0, -y * rise, -1 / 128, 0)
        let offset = SIMD4<Float>(0, 0, 0.75, 1) - u * Float(view.camera.x) - v * Float(view.camera.y)
        transform = simd_float4x4(columns: (u, v, z, offset))
    }

    func visible(_ pose: SIMD4<Float>) -> Bool {
        let p = transform * SIMD4(pose.x, pose.y, pose.z, 1)
        return abs(p.x) <= margin.x && abs(p.y) <= margin.y
    }
}

// The front bumper is the anchor. Extend the body back down the slope.
struct OrbitVehicle {
    // Same class order, dimensions and paint indices as app/src/map/cars.ts.
    static let models: [(length: Float, width: Float, paint: [SIMD4<Float>])] = [
        (4.5, 1.9, [0xef5d5d, 0xff9f43, 0xffd43b, 0x51cf66, 0x22b8cf,
                    0x4c8dff, 0x9775fa, 0xf783ac, 0xf8f9fa].map(OrbitMesh.rgb)),
        (6.5, 2.15, [0xf4f7fb, 0xe8f4f8, 0xfff3d6, 0xe3f6e8].map(OrbitMesh.rgb)),
        (10.5, 2.35, [0xe89b3c, 0xd96b43, 0x7b8ea8, 0xc7a354, 0x5c9ead].map(OrbitMesh.rgb)),
        (10, 2.4, [OrbitMesh.rgb(0x10b6ae)]),
    ]

    let pose: SIMD4<Float> // x, y, height, grade
    let heading: SIMD2<Float>
    let kind: Int
    let tint: SIMD4<Float>
}

extension Status {
    func orbitVehicles(blend: CGFloat, visible: OrbitUniforms? = nil, into vehicles: inout [[OrbitVehicle]]) {
        for i in vehicles.indices { vehicles[i].removeAll(keepingCapacity: true) }
        let count = positions.count / VehiclePose.stride
        guard orbit.count == count * 3, motion.count == positions.count else { return }
        for row in 0..<count {
            if let vehicle = orbitVehicle(row: row, blend: blend, visible: visible) {
                vehicles[vehicle.kind].append(vehicle)
            }
        }
    }

    func orbitVehicle(row: Int, blend: CGFloat, visible: OrbitUniforms? = nil) -> OrbitVehicle? {
        let i = row * VehiclePose.stride, j = row * 3
        guard i + 4 < positions.count, motion.count == positions.count, j + 2 < orbit.count else { return nil }
        let vehicle = VehiclePose(positions: positions, motion: motion, at: i, blend: blend)
        let height = orbit[j] + Float(blend) * (orbit[j + 1] - orbit[j])
        let pose = SIMD4(Float(vehicle.point.x), Float(vehicle.point.y), height, orbit[j + 2])
        guard visible?.visible(pose) != false else { return nil }
        let kind = Int(positions[i + 4])
        let model = OrbitVehicle.models[kind]
        let paint = Int(positions[i + 3]) % model.paint.count
        return OrbitVehicle(pose: pose,
            heading: SIMD2(Float(cos(vehicle.heading)), Float(sin(vehicle.heading))), kind: kind,
            tint: model.paint[paint])
    }
}
