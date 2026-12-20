import Foundation

extension OrbitMesh {
    // Match the web renderer's sections in strips.ts. At a bend, adjacent
    // faces share one pair of corners. Limit the join at sharp turns.
    struct Section {
        var p: Point
        var normal = Point.zero
        var distance: Float = 0

        func at(_ offset: Float, _ z: Float) -> Point {
            p + normal * offset + Point(0, 0, z)
        }
    }

    static func sections(_ data: [Float], from: Int, count: Int, level: Float = 0) -> [Section] {
        var path = [Section]()
        path.reserveCapacity(count)
        for i in 0..<count {
            let at = from + i * (level == 0 ? 2 : 3)
            let p = Point(data[at], data[at + 1], level == 0 ? 0 : data[at + 2] * level)
            guard let last = path.last else {
                path.append(Section(p: p))
                continue
            }
            let d = p - last.p, length = hypot(d.x, d.y)
            if length < 0.001 { continue }
            let n = Point(-d.y, d.x, 0) / length
            let scale = max(0.5, 1 + (n * last.normal).sum())
            path[path.count - 1].normal = (last.normal + n) / scale
            path.append(Section(p: p, normal: n, distance: last.distance + length))
        }
        return path
    }

    // Two vertices per section, shared by the quads on either side.
    mutating func strip(_ path: [Section], _ half: Float, _ z: Float,
                                _ color: Color, end: Color? = nil, material: OrbitVertex.Material = .plain) {
        guard let length = path.last?.distance, length > 0 else { return }
        let change = ((end ?? color) - color) / length
        for s in path {
            let tint = color + change * s.distance
            let i = vertex(s.at(-half, z), tint, material, SIMD2(s.distance, -half), half)
            vertex(s.at(half, z), tint, material, SIMD2(s.distance, half), half)
            if s.distance > 0 { indices.append(contentsOf: [i - 2, i - 1, i, i, i - 1, i + 1]) }
        }
    }

    private static func asphalt(_ speed: Float) -> Color {
        switch Int((speed * 3.6).rounded()) {
        case 120: return rgb(0x69778f)
        case 90: return rgb(0xb3b0a4)
        case 70: return rgb(0xefbb78)
        default: return rgb(speed >= 12 ? 0xffe9a8 : 0xfbf7ec)
        }
    }

    mutating func roads(_ orbit: OrbitMap, laneWidth: Float, clearing: inout Clearing) {
        var piers = [Point]()
        var offset = 0
        while offset < orbit.sidewalks.count {
            let count = Int(orbit.sidewalks[offset])
            let path = Self.sections(orbit.sidewalks, from: offset + 1, count: count)
            offset += 1 + count * 2
            for s in path {
                let i = vertex(s.at(0, -0.05), Self.concrete, .sidewalk, SIMD2(s.distance, 0))
                vertex(s.at(orbit.sidewalkWidth, -0.05), Self.rgb(0xede6d7), .sidewalk, SIMD2(s.distance, 1))
                if s.distance > 0 { indices.append(contentsOf: [i - 2, i - 1, i, i, i - 1, i + 1]) }
            }
        }
        // The bridge rows describe only the structure under a ground road.
        let bridges = orbit.bridges
        var at = 0
        while at < bridges.count {
            let count = Int(bridges[at]), half = bridges[at + 1] / 2
            let path = Self.sections(bridges, from: at + 3, count: count)
            strip(path, half + 1.85, -0.09, Self.concrete)
            let start = indices.count
            for edge in [half + 1.4, -half - 1.4] {
                bridgeRail(path, edge: edge, speed: bridges[at + 2])
            }
            casters.append(start..<indices.count)
            at += 3 + count * 2
        }
        for raised in [false, true] {
            let start = indices.count
            let rows = raised ? orbit.raised : orbit.pavement
            let header = raised ? 5 : 4
            at = 0
            while at < rows.count {
                let count = Int(rows[at]), kind = raised ? Int(rows[at + 1]) : 0
                let path = Self.sections(rows, from: at + header, count: count, level: raised ? orbit.levelHeight : 0)
                let speed = rows[at + (raised ? 3 : 1)]
                if kind == 0 {
                    let half = rows[at + 2] / 2
                    pavement(path, half, raised, clearing: &clearing, piers: &piers)
                    // A taper can overlap a through lane. Leave it below
                    // the main surface, and above the kerb at -0.035 m.
                    let end = rows[at + header - 1]
                    var depth: Float = half < laneWidth ? -0.016 : 0
                    if speed != end { depth -= 0.008 }
                    strip(path, half, depth, Self.asphalt(speed), end: Self.asphalt(end), material: .road)
                } else {
                    paint(path, kind - 1, speed, laneWidth)
                }
                at += header + count * (raised ? 3 : 2)
            }
            if raised { casters.append(start..<indices.count) }
        }
        let lines = orbit.markings
        at = 0
        while at < lines.count {
            let count = Int(lines[at])
            let path = Self.sections(lines, from: at + 3, count: count)
            paint(path, Int(lines[at + 1]), lines[at + 2], laneWidth)
            at += 3 + count * 2
        }
        junctions(orbit.junctions, level: 0, clearing: &clearing)
        let raisedStart = indices.count
        junctions(orbit.raisedJunctions, level: orbit.levelHeight, clearing: &clearing)
        casters.append(raisedStart..<indices.count)
        for p in piers where clearing.height(p) > p.z - 2 {
            let base = Self.rectangle(Point(p.x, p.y, -0.25), Point(0.85, 0, 0), Point(0, 0.85, 0))
            walls(base, p.z - 0.35, Self.concrete)
        }
    }

    private mutating func pavement(_ path: [Section], _ half: Float, _ raised: Bool,
                                   clearing: inout Clearing, piers: inout [Point]) {
        strip(path, half + 0.55, -0.035, Self.ink)
        let edge = half + 1.2
        if raised { strip(path, edge, -0.075, Self.concrete) }
        var next: Float = 0, pier: Float = 13
        for (a, b) in zip(path, path.dropFirst()) {
            let step = (b.p - a.p) / (b.distance - a.distance)
            while next <= b.distance {
                clearing.cover(a.p + step * (next - a.distance), x: half + 6, y: half + 6)
                next += 6
            }
            guard raised else { continue }
            while pier <= b.distance {
                let p = a.p + step * (pier - a.distance)
                if p.z > 2 { piers.append(p) }
                pier += 26
            }
            for side in [edge, -edge] {
                face([a.at(side, -0.075), b.at(side, -0.075), b.at(side, -0.85), a.at(side, -0.85)],
                     Self.rgb(0x948e89))
            }
        }
    }

    private mutating func junctions(_ data: [Float], level: Float, clearing: inout Clearing) {
        var at = 0
        while at < data.count {
            let count = Int(data[at])
            let z = level == 0 ? 0 : data[at + 1] * level
            at += level == 0 ? 1 : 2
            let radius = data[at], color = Self.asphalt(data[at + 1])
            let p = Point(data[at + 2], data[at + 3], z + 0.015)
            clearing.cover(p, x: radius + 5, y: radius + 5)
            at += 4
            let rim = (0..<count).map { i in Point(data[at + 2 * i], data[at + 2 * i + 1], p.z) }
            at += count * 2
            face(rim, color, .road)
            if z > 0 && count == 2 {
                // A square end needs only one double-sided face.
                let down = Point(0, 0, 0.85)
                face([rim[0], rim[1], rim[1] - down, rim[0] - down], Self.concrete)
            } else if z > 0 {
                walls(rim, -0.85, Self.concrete)
            }
            if radius > 0 {
                let ring = (0..<16).map { i -> Point in
                    let angle = Float(i) * .pi / 8
                    return p + Point(cos(angle) * radius, sin(angle) * radius, 0)
                }
                face(ring, color, .road)
            }
        }
    }

    private mutating func paint(_ path: [Section], _ kind: Int, _ speed: Float, _ lane: Float) {
        let surface = Self.asphalt(speed)
        if kind == 5 {
            strip(path, lane / 2, 0.035, surface + (Self.ink - surface) * 0.23)
            return
        }
        let color = (speed * 3.6).rounded() == 120 ? Self.rgb(0xfffdf5) : Self.ink
        let half: Float = kind == 0 || kind == 1 ? 0.215 : kind == 7 ? 0.24 : 0.16
        let dash: Float, gap: Float
        switch kind {
        case 0: (dash, gap) = (2.4, 3.2)
        case 2: (dash, gap) = (1.6, 3.4)
        case 7: (dash, gap) = (2.5, 1)
        default:
            strip(path, half, 0.06, color)
            return
        }
        // Keep the dash phase through bends and interpolate both edges
        // in three dimensions so the paint never flattens a ramp.
        let period = dash + gap
        for (a, b) in zip(path, path.dropFirst()) {
            func point(_ d: Float, _ side: Float) -> Point {
                let start = a.at(side, 0.06), end = b.at(side, 0.06)
                return start + (end - start) * ((d - a.distance) / (b.distance - a.distance))
            }
            var d = floor(a.distance / period) * period + gap / 2
            while d < b.distance {
                let start = max(d, a.distance), end = min(d + dash, b.distance)
                if start < end {
                    face([point(start, half), point(start, -half), point(end, -half), point(end, half)], color)
                }
                d += period
            }
        }
    }
}
