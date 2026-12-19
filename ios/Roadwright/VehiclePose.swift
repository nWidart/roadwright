import CoreGraphics

// Rust pairs each vehicle with its own previous pose, even when other
// vehicles disappear or the order changes. Both arrays use the same stride.
struct VehiclePose {
    static let stride = 5

    // Grow around the vehicle centre at town scale. Cap the footprint in dense queues.
    static func body(zoom: CGFloat) -> CGRect {
        let scale = min(2, max(1, 0.8 / zoom))
        return CGRect(x: -2.5 - 2.5 * scale, y: -1.5 * scale, width: 5 * scale, height: 3 * scale)
    }
    let point: CGPoint
    let heading: CGFloat
    let isBus: Bool

    init(positions: [Float], motion: [Float], at i: Int, blend: CGFloat) {
        isBus = positions[i + 4] == 3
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

private let brakeLight = CGColor(red: 1, green: 0.13, blue: 0.08, alpha: 1)

// The host benchmark draws the same vehicle layer into an offscreen bitmap.
extension Status {
    func drawVehicles(in ctx: CGContext, zoom: CGFloat, blend: CGFloat,
                      carColor: CGColor, busColor: CGColor, ink: CGColor)
    {
        let body = VehiclePose.body(zoom: zoom)
        let visible = ctx.boundingBoxOfClipPath.insetBy(dx: -10, dy: -10)
        ctx.saveGState()
        defer { ctx.restoreGState() }
        // Each local transform restores the car paint after a bus.
        ctx.setFillColor(carColor)
        ctx.setStrokeColor(ink)
        ctx.setLineWidth(0.3 * body.height)
        for i in stride(from: 0, to: positions.count, by: VehiclePose.stride) {
            let pose = VehiclePose(positions: positions, motion: motion, at: i, blend: blend)
            guard visible.contains(pose.point) else { continue }
            ctx.saveGState()
            ctx.translateBy(x: pose.point.x, y: pose.point.y)
            ctx.rotate(by: pose.heading)
            if pose.isBus { ctx.setFillColor(busColor) }
            ctx.fill(body)
            ctx.stroke(body)
            // Use the two simulation poses so the lights stay steady between ticks and on pause.
            if zoom >= 3, positions[i] == motion[i], positions[i + 1] == motion[i + 1] {
                ctx.setFillColor(brakeLight)
                ctx.fill(CGRect(x: -5.3, y: -1.35, width: 0.75, height: 0.8))
                ctx.fill(CGRect(x: -5.3, y: 0.55, width: 0.75, height: 0.8))
            }
            ctx.restoreGState()
        }
    }
}
