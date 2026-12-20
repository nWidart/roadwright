import Foundation

extension OrbitMesh {
    mutating func terrain(_ data: [Float]) {
        // Cover the outermost tiles even on a map without trees.
        face(Self.rectangle(Point(0, 0, -0.3), Point(8192, 0, 0), Point(0, 8192, 0)),
             Self.rgb(0xa8d672), .grass)
        var at = 0
        while at < data.count {
            let kind = data[at], width = data[at + 1], count = Int(data[at + 2])
            at += 3
            defer { at += count * 2 }
            if kind == 2 {
                let river = Self.sections(data, from: at, count: count)
                strip(river, width / 2 + 9, -0.22, Self.rgb(0xf3e3a6), material: .sand)
                strip(river, width / 2 + 1, -0.19, Self.rgb(0x418fa9))
                strip(river, width / 2, -0.16, Self.rgb(0x74c7ec), material: .water)
                continue
            }
            guard count >= 3 else { continue }
            let z: Float = kind == 3 ? -0.25 : -0.16
            let rim = (0..<count).map { i in Point(data[at + 2 * i], data[at + 2 * i + 1], z) }
            let center = rim.reduce(Point.zero, +) / Float(count)
            if kind == 1 {
                mountain(center, rim)
            } else if kind == 3 {
                face([center] + rim + [rim[0]], Self.rgb(0x82c455), .field)
            } else {
                for (extra, height, tint) in [(Float(9), Float(-0.22), 0xf3e3a6), (1, -0.19, 0x418fa9)] {
                    let bank = rim.map { p -> Point in
                        let d = p - center
                        let q = p + d * (extra / max(1, hypot(d.x, d.y)))
                        return Point(q.x, q.y, height)
                    }
                    face([Point(center.x, center.y, height)] + bank + [bank[0]], Self.rgb(tint),
                         extra == 1 ? .plain : .sand)
                }
                // A lake uses radius in place of distance across a river.
                let blue = Self.rgb(0x74c7ec)
                // A tiny depth bias lets the deeper colour win wherever
                // shorelines overlap, regardless of the order of the lakes.
                let first = vertex(center + Point(0, 0, 0.02), blue, .water, .zero, 1)
                for point in rim { vertex(point, blue, .water, SIMD2(0, 1), 1) }
                for i in 0..<count {
                    indices += [first, first + 1 + UInt32(i), first + 1 + UInt32((i + 1) % count)]
                }
            }
        }
    }

    private mutating func mountain(_ center: Point, _ rim: [Point]) {
        let radius = rim.reduce(Float(0)) { $0 + hypot($1.x - center.x, $1.y - center.y) } / Float(rim.count)
        let height = min(85, radius * 0.65)
        let peak = center + Point(-radius * 0.12, -radius * 0.12, height)
        let start = indices.count
        let rock = [0x98969c, 0xb3b6c4, 0xd0d5e0, 0xfffdf5].map(Self.rgb)
        var base = rim
        for (level, fraction) in [Float(0.28), 0.54, 0.77].enumerated() {
            // Stagger the gullies so sunlight catches different faces on
            // each tier. Keep the outer boundary on the simulation outline.
            let ridge = rim.indices.map { i -> Point in
                let phase = Float(i) * 2.37 + Float(level) * 1.8 + center.x
                let wave = sin(phase) * 0.07 + cos(phase * 0.43) * 0.04
                let d = rim[i] - center
                let twist = Point(-d.y, d.x, 0) * (cos(phase) * 0.038)
                let p = rim[i] + (peak - rim[i]) * (fraction + wave) + twist
                return Point(p.x, p.y, height * (fraction - wave * 0.48))
            }
            for i in rim.indices {
                let j = (i + 1) % rim.count
                let d = base[i] - center
                let sun = -(d.x + d.y) / max(1, sqrt(2) * hypot(d.x, d.y))
                let shade = 0.21 - 0.11 * sun + 0.065 * sin(Float(i) * 1.7)
                let lower = rock[level == 2 && i.isMultiple(of: 3) ? 3 : level]
                let upper = rock[level + 1]
                face([base[i], base[j], ridge[j]], lower + (Self.ink - lower) * shade)
                face([base[i], ridge[j], ridge[i]], upper + (Self.ink - upper) * (shade * 0.6))
            }
            base = ridge
        }
        for i in base.indices {
            let d = base[i] - peak
            let snow = Self.rgb(d.x + d.y < 0 ? 0xfffdf5 : 0xe0e8f7)
            face([base[i], base[(i + 1) % base.count], peak], snow)
        }
        casters.append(start..<indices.count)
    }

    mutating func trees(_ data: [Float], clearing: Clearing) {
        let greens = [0x62ab52, 0x4c9f61, 0x307e62, 0x88b946, 0x4c9950]
        let circle = (0..<7).map { i -> Point in
            let a = Float(i) * 2 * .pi / 7
            return Point(cos(a), sin(a), 0)
        }
        for i in stride(from: 0, to: data.count, by: 3) {
            let p = Point(data[i], data[i + 1], -0.3)
            guard clearing.height(p).isInfinite else { continue }
            let r = data[i + 2], kind = Int(abs(p.x * 17 + p.y * 31)) % greens.count
            let green = Self.rgb(greens[kind])
            let highlight = green + (Self.rgb(0xf4ed93) - green) * 0.44
            let trunk = Self.rectangle(p, Point(0.1 * r, 0, 0), Point(0, 0.1 * r, 0))
            walls(trunk, r, Self.rgb(0x926846))
            // Join rings of shared vertices. A second skirt distinguishes
            // spruce from the broad, rounded crowns and narrow poplars.
            let profile: [(Float, Float)]
            switch kind {
            case 2: profile = [(0.92, 0.62), (0.39, 1.65), (0.72, 1.52), (0.05, 3.32)]
            case 3: profile = [(0.56, 0.8), (0.71, 1.8), (0.34, 3.0)]
            default: profile = [(0.64, 0.61), (1.03, 1.38), (0.72, 2.03)]
            }
            let bottom = vertex(p + Point(0, 0, 0.48 * r), Self.rgb(0x315e45))
            for (row, ring) in profile.enumerated() {
                let first = UInt32(vertices.count)
                for (j, d) in circle.enumerated() {
                    let light = max(0, min(1, ring.1 * 0.38 - (d.x + d.y) * 0.35))
                    let shade = green + (Self.ink - green) * 0.46
                    let point = p + (d * ring.0 + Point(0, 0, ring.1)) * r
                    let a = vertex(point, shade + (highlight - shade) * light)
                    let b = first + UInt32((j + 1) % 7)
                    if row == 0 { indices += [bottom, a, b] }
                    else { indices += [a - 7, b - 7, a, a, b - 7, b] }
                }
            }
            let tip = vertex(p + Point(-0.1, -0.12, profile.last!.1 + 0.32) * r, highlight)
            for j: UInt32 in 0..<7 { indices += [tip, tip - 7 + j, tip - 7 + (j + 1) % 7] }
        }
    }
}
