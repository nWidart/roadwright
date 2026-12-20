import Foundation

extension OrbitMesh {
    // Follow the same outside edge as the deck, including through a bend.
    // Keep the steelwork low enough for another road one level above.
    mutating func bridgeRail(_ path: [Section], edge: Float, speed: Float) {
        guard let length = path.last?.distance, length > 0 else { return }
        let steel = Self.rgb(0x425974)
        let paint = Self.rgb(speed < 12 ? 0xb54b39 : speed < 20 ? 0x367993 : 0x426fa1)
        let panels = max(1, Int(ceil(length / 36))) * 12
        let span = length / Float(panels) * 12
        let rise = span < 12 ? 0 : min(2.6, span * 0.11)
        var segment = 1
        var previous: Point?
        for i in 0...panels {
            let distance = length * Float(i) / Float(panels)
            while segment + 1 < path.count && path[segment].distance < distance { segment += 1 }
            let a = path[segment - 1], b = path[segment]
            let t = (distance - a.distance) / (b.distance - a.distance)
            let p = a.at(edge, 0) + (b.at(edge, 0) - a.at(edge, 0)) * t
            let u = Float(i % 12) / 12
            let height = 1.1 + 4 * rise * u * (1 - u)
            let top = p + Point(0, 0, height)
            let pier = i.isMultiple(of: 12)
            let r: Float = pier ? 0.38 : 0.095
            let base = Self.rectangle(p, Point(r, 0, 0), Point(0, r, 0))
            walls(base, height, pier ? Self.concrete : steel)
            if let previous {
                beam(previous, top, radius: 0.22, color: paint)
                let low = Point(previous.x, previous.y, 0.55)
                beam(low, p + Point(0, 0, 0.55), radius: 0.17, color: steel)
            }
            previous = top
        }
    }

    private mutating func beam(_ a: Point, _ b: Point, radius: Float, color: Color) {
        let d = b - a
        let side = Point(-d.y, d.x, 0) * (radius / max(0.001, hypot(d.x, d.y)))
        let base = [a + side, a - side, b - side, b + side]
        walls(base, 2 * radius, color)
        face(base.map { $0 + Point(0, 0, 2 * radius) }, color)
    }
}
