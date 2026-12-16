import Foundation
import QuartzCore

func checkTrafficRefresh() {
    func check(_ screen: Int, _ expected: Float, lowPower: Bool = false,
        thermal: ProcessInfo.ThermalState = .nominal)
    {
        let range = TrafficRefresh.range(maximum: screen, lowPower: lowPower, thermal: thermal)
        precondition(range.maximum == expected && range.preferred == expected)
        precondition(range.minimum == min(30, expected))
    }
    check(60, 60)
    check(120, 120)
    check(144, 120)
    check(0, 60)
    check(24, 24)
    check(120, 60, lowPower: true)
    check(120, 60, thermal: .serious)
    check(120, 60, thermal: .critical)
}

// Compare with individually painted rectangles. Include overlap, a bus
// crossing the clip edge, and a car just outside it that turns into view.
func checkVehicleDrawing() {
    let status = Status(tick: 0, level: 1, people: 0, vehicles: 4, budget: 0, clock: "",
        canUndo: false, canRedo: false, buildings: 0,
        positions: [5, 6, 0, 0, 0, 6, 7, 0.8, 0, 3, 14, 2, 0, 0, 3, 0, 9, -3, 0, 0],
        motion: [4, 6, 0, 0, 0, 6, 8, 0.5, 1, -1, 13, 2, 0, 0, 0, -4, 9, 3, 0, 0],
        lamps: [])
    let car = CGColor(red: 1, green: 0, blue: 0, alpha: 1)
    let bus = CGColor(red: 1, green: 1, blue: 0, alpha: 1)
    let ink = CGColor(gray: 0, alpha: 1)
    func draw(_ reference: Bool, scale: Int, blend: CGFloat) -> Data {
        let ctx = CGContext(data: nil, width: 12 * scale, height: 12 * scale, bitsPerComponent: 8,
            bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.scaleBy(x: CGFloat(scale), y: CGFloat(scale))
        ctx.setLineJoin(.round)
        if reference {
            for i in stride(from: 0, to: status.positions.count, by: VehiclePose.stride) {
                let pose = VehiclePose(positions: status.positions, motion: status.motion, at: i, blend: blend)
                ctx.saveGState()
                ctx.translateBy(x: pose.point.x, y: pose.point.y)
                ctx.rotate(by: pose.heading)
                let body = CGRect(x: -5, y: -1.5, width: 5, height: 3)
                ctx.setFillColor(pose.isBus ? bus : car)
                ctx.fill(body)
                ctx.setStrokeColor(ink)
                ctx.stroke(body, width: 0.9)
                ctx.restoreGState()
            }
        } else {
            status.drawVehicles(in: ctx, blend: blend, carColor: car, busColor: bus, ink: ink)
        }
        // The inspector draws next with the original paint and transform.
        ctx.fill(CGRect(x: 10, y: 10, width: 1, height: 1))
        ctx.flush()
        return Data(bytes: ctx.data!, count: ctx.bytesPerRow * ctx.height)
    }
    for scale in [1, 12] {
        for blend: CGFloat in [0, 0.5, 1] {
            precondition(draw(true, scale: scale, blend: blend) == draw(false, scale: scale, blend: blend))
        }
    }
}
