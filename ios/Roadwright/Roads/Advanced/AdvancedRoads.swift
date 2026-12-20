import Foundation

// The first two taps set a baseline. Rust fits blocks to it and lays
// out the cross streets when the player chooses the far edge.
struct RoadGrid {
    var origin: CGPoint?
    var axis: CGPoint?
    var hover: CGPoint?

    mutating func point(at point: CGPoint, ended: Bool) -> Bool {
        guard let origin else {
            if ended { self.origin = point }
            hover = ended ? nil : point
            return true
        }
        let dx = point.x - origin.x, dy = point.y - origin.y
        let distance = hypot(dx, dy)
        let step = CGFloat.pi / 12
        let angle = (atan2(dy, dx) / step + 0.5).rounded(.down) * step
        let end = CGPoint(x: origin.x + cos(angle) * distance, y: origin.y + sin(angle) * distance)
        hover = ended ? nil : end
        guard distance >= 12 else { return false }
        if ended { axis = end }
        return true
    }

    // Show one cross street at each block boundary, as in the web preview.
    func guide(block: Int) -> [CGPoint] {
        guard let origin else { return hover.map { [$0] } ?? [] }
        guard let end = axis ?? hover else { return [origin] }
        let dx = end.x - origin.x, dy = end.y - origin.y
        let distance = hypot(dx, dy)
        guard distance >= 1 else { return [origin] }
        let count = max(1, min(16, Int((distance / CGFloat(block)).rounded())))
        return (0...count).map { i in
            let t = CGFloat(i * block) / distance
            return CGPoint(x: origin.x + t * dx, y: origin.y + t * dy)
        }
    }

    func edit(to point: CGPoint, block: Int) -> RoadEdit? {
        guard let origin, let axis else { return nil }
        return .grid(a: Float(origin.x), b: Float(origin.y), x: Float(axis.x), y: Float(axis.y),
                     farX: Float(point.x), farY: Float(point.y), block: Float(block))
    }

    var hint: String {
        if origin == nil { return "Tap a corner of the grid" }
        if axis == nil { return "Tap the other end of the first side" }
        return "Hold to preview the far edge · Lift to build"
    }
}

struct TrafficBrush {
    var path: [Float] = []
    var vehicles: [Float] = []
    var levels: [Float] = []
    var released = false
    var canClear: Bool { released && !vehicles.isEmpty }

    var hint: String {
        if path.isEmpty { return "Brush over vehicles to select them" }
        let count = vehicles.count / 2
        let label = count == 1 ? "1 vehicle" : "\(count) vehicles"
        return canClear ? "\(label) · Clearing cannot be undone" : label
    }
}

extension TrafficBrush {
    init(path: [Float], triples: [Float], released: Bool) {
        self.init(path: path, released: released)
        for i in stride(from: 0, to: triples.count - 2, by: 3) {
            vehicles.append(contentsOf: triples[i...i + 1])
            levels.append(triples[i + 2])
        }
    }
}

extension Stroke {
    var roadPath: [Float] {
        let path = dragged ? [origin] + trace : [point]
        return path.flatMap { [Float($0.x), Float($0.y)] }
    }
}
