import Foundation

// Keep each vertex at 32 bytes. The last coordinate stores strip width.
struct OrbitVertex {
    enum Material: UInt32 {
        case plain, windows, glass, grass, field, water, road, sidewalk, sand
    }

    let point: SIMD4<Float>
    let uv: SIMD2<Float>
    let paint: SIMD4<UInt8>
    let style: UInt32
    var position: SIMD3<Float> { SIMD3(point.x, point.y, point.z) }
    var color: SIMD4<Float> { SIMD4<Float>(paint) / 255 }
    var material: Material { Material(rawValue: style)! }

    init(_ p: SIMD3<Float>, _ tint: SIMD4<Float>, _ material: Material = .plain,
         _ uv: SIMD2<Float> = .zero, _ width: Float = 0) {
        point = SIMD4(p, width)
        self.uv = uv
        let rgb = tint.clamped(lowerBound: .zero, upperBound: .one)
        paint = SIMD4<UInt8>((rgb * 255).rounded(.toNearestOrAwayFromZero))
        style = material.rawValue
    }
}

struct OrbitMesh {
    var vertices = [OrbitVertex]()
    var indices = [UInt32]()

    typealias Point = SIMD3<Float>
    typealias Color = SIMD4<Float>

    var lots = [[OrbitArt.Placement]]()
    var casters = [Range<Int>]()
    var parking = [UInt32: [OrbitParking.Bay]]()

    init(_ map: TownMap) {
        guard let orbit = map.orbit else { return }
        let estimate = map.trees.count * 10 + orbit.pavement.count * 4
        vertices.reserveCapacity(estimate)
        indices.reserveCapacity(estimate * 3)
        var clearing = Clearing()
        terrain(map.terrain)
        if let art = OrbitArt.shared {
            // Keep the same model order as OrbitMetal's flat list of meshes.
            var firstVariant = [Int]()
            for lot in art.lots {
                firstVariant.append(lots.count)
                lots += Array(repeating: [], count: lot.variants.count)
            }
            for i in stride(from: 0, to: map.buildings.count, by: 6) {
                let plot = map.plot(at: i)
                guard let building = OrbitArt.Building(plot) else { continue }
                lots[firstVariant[building.model] + building.variant].append(building.placement)
                if orbit.parkingPlots.indices.contains(i / 6) {
                    let id = orbit.parkingPlots[i / 6]
                    let heading = SIMD2(-cos(plot.facing), -sin(plot.facing))
                    parking[id] = building.mesh.bays.map { bay in
                        let p = building.placement.world(Point(bay, 0))
                        return OrbitParking.Bay(center: SIMD2(p.x, p.y), heading: heading)
                    }
                }
                let c = abs(cos(plot.facing)), s = abs(sin(plot.facing))
                clearing.cover(Point(plot.x, plot.y, -0.12), x: (c * plot.depth + s * plot.width) / 2 + 3,
                               y: (s * plot.depth + c * plot.width) / 2 + 3)
            }
        }
        roads(orbit, laneWidth: map.laneWidth, clearing: &clearing)
        let start = indices.count
        trees(map.trees, clearing: clearing)
        casters.append(start..<indices.count)
    }

    static func rgb(_ hex: Int) -> Color {
        Color(Float(hex >> 16), Float((hex >> 8) & 255), Float(hex & 255), 255) / 255
    }

    static let ink = rgb(0x2b3350)
    static let concrete = rgb(0xd8cdbb)

    @discardableResult
    mutating func vertex(_ point: Point, _ color: Color, _ material: OrbitVertex.Material = .plain,
                         _ uv: SIMD2<Float> = .zero, _ width: Float = 0) -> UInt32 {
        vertices.append(OrbitVertex(point, color, material, uv, width))
        return UInt32(vertices.count - 1)
    }

    // All faces are convex, or sampled radially around their first point.
    mutating func face(_ points: [Point], _ color: Color, _ material: OrbitVertex.Material = .plain) {
        guard points.count >= 3 else { return }
        let start = UInt32(vertices.count)
        for point in points { vertex(point, color, material) }
        for i in 2..<points.count {
            let end = start + UInt32(i)
            indices.append(contentsOf: [start, end - 1, end])
        }
    }

    // Light comes from the north west, fixed in the world as the camera turns.
    mutating func walls(_ base: [Point], _ rise: Float, _ color: Color) {
        let up = Point(0, 0, rise)
        for i in base.indices {
            let a = base[i], b = base[(i + 1) % base.count]
            let d = b - a
            let light = (d.x - d.y) / max(0.001, hypot(d.x, d.y))
            face([a, b, b + up, a + up], color + (Self.ink - color) * (0.23 - 0.14 * light))
        }
    }

    static func rectangle(_ p: Point, _ front: Point, _ side: Point) -> [Point] {
        [p + front + side, p - front + side, p - front - side, p + front - side]
    }

    // Only the static build needs this grid. Use the lowest occupied
    // height in each square to keep trees and bridge supports off streets.
    struct Clearing {
        private var floor = [SIMD2<Int>: Float]()

        private func cell(_ p: Point) -> SIMD2<Int> {
            SIMD2(Int((p.x / 8).rounded(.down)), Int((p.y / 8).rounded(.down)))
        }

        mutating func cover(_ p: Point, x: Float, y: Float) {
            let extent = Point(x, y, 0)
            let low = cell(p - extent), high = cell(p + extent)
            for i in low.x...high.x {
                for j in low.y...high.y {
                    let key = SIMD2(i, j)
                    floor[key] = min(floor[key] ?? .infinity, p.z)
                }
            }
        }

        func height(_ p: Point) -> Float { floor[cell(p)] ?? .infinity }
    }

}
