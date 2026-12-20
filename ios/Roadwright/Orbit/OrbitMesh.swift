import Foundation

struct OrbitVertex {
    var position: SIMD3<Float>
    var color: SIMD4<Float>
}

struct OrbitMesh {
    var vertices = [OrbitVertex]()
    var indices = [UInt32]()

    typealias Point = SIMD3<Float>
    typealias Color = SIMD4<Float>

    init(_ map: TownMap) {
        guard let orbit = map.orbit else { return }
        // Six vertices per tree, about forty per lot and two edges
        // each for the ground surface and its kerbs.
        let estimate = map.trees.count * 2 + map.buildings.count * 7 + orbit.pavement.count * 2
        vertices.reserveCapacity(estimate)
        indices.reserveCapacity(estimate * 2)
        var clearing = Clearing()
        // The renderer clears to grass. Land, banks, water and lots
        // sit below the kerbs so a street can start at zero metres.
        terrain(map.terrain)
        buildings(map.buildings, clearing: &clearing)
        roads(orbit, laneWidth: map.laneWidth, clearing: &clearing)
        trees(map.trees, clearing: clearing)
    }

    static func rgb(_ hex: Int) -> Color {
        Color(Float(hex >> 16), Float((hex >> 8) & 255), Float(hex & 255), 255) / 255
    }

    static let ink = rgb(0x2b3350)
    static let concrete = rgb(0xd8cdbb)

    @discardableResult
    mutating func vertex(_ point: Point, _ color: Color) -> UInt32 {
        vertices.append(OrbitVertex(position: point, color: color))
        return UInt32(vertices.count - 1)
    }

    // All faces are convex, or sampled radially around their first point.
    mutating func face(_ points: [Point], _ color: Color) {
        guard points.count >= 3 else { return }
        let start = UInt32(vertices.count)
        for point in points { vertex(point, color) }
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

    // Picking and previews use the same shell as the static mesh.
    struct Building {
        private static let heights: [Float] = [5.6, 7.6, 11.2, 5.2, 6.8, 8.8, 10.8, 15.6, 20.4, 5.6, 6.4, 6.4, 6, 7.6, 8, 10.4]
        let p, forward, side, front, half, across, center: Point
        let height: Float
        let peak: Point?

        init?(_ x: Float, _ y: Float, facing: Float, model: Int, width: Float, depth: Float) {
            guard Self.heights.indices.contains(model) else { return nil }
            p = Point(x, y, -0.12)
            forward = Point(cos(facing), sin(facing), 0)
            side = Point(-forward.y, forward.x, 0) * (width / 2)
            front = forward * (depth / 2)
            half = front * (model == 9 ? 0.36 : 0.56)
            across = side * (model == 9 ? 0.32 : 0.79)
            center = p - front * 0.18
            height = Self.heights[model]
            peak = model < 2 || model == 9 ? center + Point(0, 0, height + 2.8) : nil
        }
    }

    private mutating func buildings(_ data: [Float], clearing: inout Clearing) {
        // Model::ALL order. A pitched roof for houses and barns, a
        // glazed front for shops and offices and a yard for industry.
        let roofs = [0xf2695c, 0xe8804a, 0xd9534f, 0x2ea7c8, 0x2ea7c8, 0x2ea7c8,
                     0x4b74c9, 0x4b74c9, 0x4b74c9, 0xc94f3d, 0xd9753b, 0x6c758a,
                     0x3b86c4, 0xf2ae43, 0xd9753b, 0x525c73]
        for i in stride(from: 0, to: data.count, by: 6) {
            let model = Int(data[i + 3])
            guard let building = Building(data[i], data[i + 1], facing: data[i + 2], model: model,
                                          width: data[i + 4], depth: data[i + 5]) else { continue }
            let p = building.p, forward = building.forward, side = building.side, front = building.front
            clearing.cover(p, x: abs(side.x) + abs(front.x) + 3, y: abs(side.y) + abs(front.y) + 3)
            let lot = model == 9 ? 0xe4c75c : model < 3 ? 0xd3ecaa : 0xc9c1b1
            face(Self.rectangle(p, front, side), Self.rgb(lot))
            let half = building.half, across = building.across, center = building.center, height = building.height
            let roof = Self.rgb(roofs[model])
            let base = Self.rectangle(center, half, across)
            let top = base.map { $0 + Point(0, 0, height) }
            let wall = Self.rgb(model < 6 || model == 9 ? 0xfff1d4 : 0xc4d4e5)
            // Project the roof onto the grass, below the street and entrance.
            let shadow = center + Point(height * 0.32, height * 0.21, 0.01)
            face(Self.rectangle(shadow, half, across), Self.rgb(lot) * 0.72 + Self.ink * 0.28)
            walls(base, height, wall)
            if let peak = building.peak {
                let a = peak + across, b = peak - across
                face([top[0], top[1], a], wall)
                face([top[2], top[3], b], wall)
                let shade = (Self.ink - roof) * 0.22
                face([top[0], a, b, top[3]], roof + (forward.x + forward.y > 0 ? shade : .zero))
                face([top[1], a, b, top[2]], roof + (forward.x + forward.y > 0 ? .zero : shade))
            } else {
                face(top, roof)
            }
            // Keep windows legible as the player turns past the rear wall.
            if model < 9 {
                let pane = Self.rgb(0x608498)
                let floors = max(1, Int(height / 4))
                for floor in 0..<floors {
                    let rise = Point(0, 0, height * (Float(floor) + 0.55) / Float(floors))
                    for sign: Float in [-1, 1] {
                        let rear = center - half - forward * 0.05 + across * (0.53 * sign)
                        face(Self.rectangle(rear + rise, across * 0.21, Point(0, 0, 0.76)), pane)
                        let end = center + across * (1.01 * sign)
                        face(Self.rectangle(end + rise, half * 0.46, Point(0, 0, 0.76)), pane)
                    }
                }
            }
            let shop = (3...8).contains(model)
            let door = center + half + forward * 0.04
            let glass = door + Point(0, 0, shop ? height * 0.48 : 1.4)
            face(Self.rectangle(glass, across * (shop ? 0.83 : 0.12),
                                Point(0, 0, shop ? height * 0.32 : 1.4)), Self.rgb(shop ? 0x5796ac : 0x705347))
            let drive = Point(-forward.y, forward.x, 0) * (shop ? 2.75 : 1.8)
            face(Self.rectangle(p + front * 0.65 + Point(0, 0, 0.03), front * 0.35, drive), Self.rgb(0xfbf7ec))
        }
    }

    private mutating func trees(_ data: [Float], clearing: Clearing) {
        let crowns = [0x5fb04e, 0x4f9d4b, 0x3c8a5a]
        for i in stride(from: 0, to: data.count, by: 3) {
            let p = Point(data[i], data[i + 1], -0.2)
            guard clearing.height(p).isInfinite else { continue }
            let r = data[i + 2], kind = (i / 3) % 3
            // Share the six corners of a faceted crown.
            let color = Self.rgb(crowns[kind])
            let light = color + (Color(repeating: 1) - color) * 0.22
            let tip = vertex(p + Point(0, 0, r * (kind == 2 ? 3.6 : 2.6)), light)
            let foot = vertex(p, Self.rgb(0x375d3e))
            for j in 0..<4 {
                let dx: Float = j == 0 ? 1 : j == 2 ? -1 : 0
                let dy: Float = j == 1 ? 1 : j == 3 ? -1 : 0
                let corner = vertex(p + Point(dx, dy, 0.9) * r, j < 2 ? color + (Self.ink - color) * 0.27 : color)
                let previous = j == 0 ? foot + 4 : corner - 1
                indices.append(contentsOf: [tip, previous, corner, foot, corner, previous])
            }
        }
    }
}
