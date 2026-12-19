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
func checkVehicleDrawing(_ frame: Status) {
    var status = frame
    status.vehicles = 4
    status.positions = [5, 6, 0, 0, 0, 6, 7, 0.8, 0, 3, 14, 2, 0, 0, 3, 0, 9, -3, 0, 0]
    status.motion = [4, 6, 0, 0, 0, 6, 8, 0.5, 1, -1, 13, 2, 0, 0, 0, -4, 9, 3, 0, 0]
    let car = CGColor(red: 1, green: 0, blue: 0, alpha: 1)
    let bus = CGColor(red: 1, green: 1, blue: 0, alpha: 1)
    let ink = CGColor(gray: 0, alpha: 1)
    func draw(_ reference: Bool, scale: Int, blend: CGFloat, zoom: CGFloat = 1) -> Data {
        let ctx = CGContext(data: nil, width: 12 * scale, height: 12 * scale, bitsPerComponent: 8,
            bytesPerRow: 12 * scale * 4, space: CGColorSpaceCreateDeviceRGB(),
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
            status.drawVehicles(in: ctx, zoom: zoom, blend: blend, carColor: car, busColor: bus, ink: ink)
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

    // Hold the final pose fixed. Only a stop at close zoom should light the rear corners.
    status.vehicles = 1
    status.positions = [7, 5, 0, 0, 0]
    func pixels(zoom: CGFloat, previous: CGPoint, blend: CGFloat = 1) -> Data {
        status.motion = [Float(previous.x), Float(previous.y), 0, 0, 0]
        return draw(false, scale: 10, blend: blend, zoom: zoom)
    }
    let stopped = CGPoint(x: 7, y: 5)
    let moving = pixels(zoom: 3, previous: CGPoint(x: 6, y: 5))
    precondition(pixels(zoom: 3, previous: CGPoint(x: 7, y: 4)) == moving)
    precondition(pixels(zoom: 2.99, previous: stopped) == moving)
    let lit = pixels(zoom: 3, previous: stopped)
    precondition(lit != moving && lit == pixels(zoom: 3, previous: stopped, blend: 0.5))
    for y in [60, 70, 80] {
        let start = (120 * y + 22) * 4
        let range = start..<(start + 4)
        precondition((lit[range] != moving[range]) == (y != 70))
    }
}
