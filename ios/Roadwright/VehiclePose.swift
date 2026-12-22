import CoreGraphics

// Rust pairs each vehicle with its own previous pose, even when other
// vehicles disappear or the order changes. Both arrays use the same stride.
struct VehiclePose {
    static let stride = 5

    // How much larger than life a vehicle is at town scale. Cap the footprint in dense queues.
    static func growth(zoom: CGFloat) -> CGFloat { min(2, max(1, 0.8 / zoom)) }
    let point: CGPoint
    let heading: CGFloat

    init(positions: [Float], motion: [Float], at i: Int, blend: CGFloat) {
        let current = positions.point(i)
        let angle = CGFloat(positions[i + 2])
        guard blend < 1 else {
            point = current
            heading = angle
            return
        }

        // Match the web renderer's acceleration correction and shortest turn.
        let previous = motion.point(i)
        let curve = blend * (1 - blend)
        point = CGPoint(
            x: previous.x + (current.x - previous.x) * blend + CGFloat(motion[i + 3]) * curve,
            y: previous.y + (current.y - previous.y) * blend + CGFloat(motion[i + 4]) * curve)
        let start = CGFloat(motion[i + 2])
        var turn = angle - start
        if turn > .pi { turn -= 2 * .pi }
        if turn < -.pi { turn += 2 * .pi }
        heading = start + turn * blend
    }
}
