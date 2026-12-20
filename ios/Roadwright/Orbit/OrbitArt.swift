import Foundation

// The app and host checks both keep the baked catalogue next to the executable.
struct OrbitArt: Decodable {
    static let shared: OrbitArt? = {
        guard let path = Bundle.main.url(forResource: "Orbit", withExtension: "json"),
              let data = try? Data(contentsOf: path) else { return nil }
        return try? JSONDecoder().decode(Self.self, from: data)
    }()

    struct Lot: Decodable {
        let width, depth: Float
        let seeds: [Int]
        let variants: [Model]
    }

    struct Model: Decodable {
        let vertices: [OrbitVertex]
        let indices: [UInt32]
        let bays: [SIMD2<Float>]
        let roof: SIMD3<Float>

        private enum CodingKeys: CodingKey { case points, indices, bays }

        init(from decoder: Decoder) throws {
            let data = try decoder.container(keyedBy: CodingKeys.self)
            let points = try data.decode([Float].self, forKey: .points)
            bays = try data.decodeIfPresent([SIMD2<Float>].self, forKey: .bays) ?? []
            indices = try data.decode([UInt32].self, forKey: .indices)
            let points3D = stride(from: 0, to: points.count, by: 7).map { i in
                let style = points[i + 6]
                return OrbitVertex(SIMD3(points[i], points[i + 1], points[i + 2]),
                                   OrbitMesh.rgb(Int(points[i + 3])),
                                   style == 0 ? .plain : style == 1 ? .windows : .glass,
                                   SIMD2(points[i + 4], points[i + 5]))
            }
            vertices = points3D
            // Put pins on a broad roof, away from chimneys and lamp posts.
            var largest: Float = 0
            var anchor = SIMD3<Float>.zero
            for i in stride(from: 0, to: indices.count, by: 3) {
                let a = points3D[Int(indices[i])].position
                let b = points3D[Int(indices[i + 1])].position
                let c = points3D[Int(indices[i + 2])].position
                guard min(a.z, b.z, c.z) > 3 else { continue }
                let area = abs((b.x - a.x) * (c.y - a.y) - (b.y - a.y) * (c.x - a.x))
                if area > largest {
                    largest = area
                    anchor = (a + b + c) / 3
                }
            }
            roof = anchor
        }
    }

    let lots: [Lot]
    let vehicles: [Model]

    // A saved design selects the same variant after a move, paste or reload.
    struct Building {
        let model, variant: Int
        let mesh: Model
        let placement: Placement

        init?(_ plot: Plot) {
            let index = Int(plot.model)
            guard let art = OrbitArt.shared, art.lots.indices.contains(index) else { return nil }
            let lot = art.lots[index]
            model = index
            // Regularly spaced plots often share low bits in older towns.
            let mixed = UInt32(bitPattern: plot.design) &* 0x9e3779b9
            variant = lot.seeds[Int((UInt64(mixed) * UInt64(lot.seeds.count)) >> 32)]
            mesh = lot.variants[variant]
            let forward = SIMD2(cos(plot.facing), sin(plot.facing))
            let side = SIMD2(-forward.y, forward.x)
            placement = Placement(center: SIMD2(plot.x, plot.y), front: forward * (plot.depth / lot.depth),
                                  side: side * (plot.width / lot.width))
        }
    }

    // Only the transform varies between instances. Picking uses the same
    // transform as the Metal vertex function, including nonstandard lots.
    struct Placement {
        let center, front, side: SIMD2<Float>

        func world(_ p: SIMD3<Float>) -> SIMD3<Float> {
            SIMD3(center + front * p.x + side * p.y, p.z)
        }
    }
}

// Both sides draw in Metal. Wind projected triangles consistently so a
// translucent preview fills their union once. Ground paint never catches taps.
extension OrbitArt.Model {
    typealias Point = SIMD3<Double>

    private static func cross(_ a: Point, _ b: Point) -> Double {
        a.x * b.y - a.y * b.x
    }

    func triangles(project: (SIMD3<Float>) -> Point, visit: (Point, Point, Point) -> Void) {
        let projected = vertices.map { project($0.position) }
        for i in stride(from: 0, to: indices.count, by: 3) {
            let a = projected[Int(indices[i])]
            guard a.z >= 0 else { continue }
            let b = projected[Int(indices[i + 1])]
            let c = projected[Int(indices[i + 2])]
            if Self.cross(b - a, c - a) > 0 { visit(a, b, c) } else { visit(a, c, b) }
        }
    }

    func hit(_ touch: Point, project: (SIMD3<Float>) -> Point) -> Double? {
        var best: Double?
        triangles(project: project) { a, second, third in
            let b = second - a, c = third - a, delta = touch - a
            let area = Self.cross(b, c)
            guard area > 0 else { return }
            let u = Self.cross(delta, c) / area, v = Self.cross(b, delta) / area
            // Metal stores corners as Floats. Allow for rounding at a shared edge.
            let tolerance = 0.00001
            guard u >= -tolerance, v >= -tolerance, u + v <= 1 + tolerance else { return }
            best = max(best ?? -.infinity, a.z + b.z * u + c.z * v)
        }
        return best
    }
}
