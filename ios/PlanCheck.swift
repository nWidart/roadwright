import CoreGraphics
import Foundation

// The look of a road preview: its heights, its paint and its refusals.
func checkPlans() throws {
    let art = try FlatArt(folder: URL(fileURLWithPath: "target/mobile/MapArt"))

    // A ramp is drawn over the ground all the way up, and its parts meet.
    precondition([0, 0.01, 0.02, 0.6, 1.4, 1.6, 9].map { PlanLine.level(of: $0) } == [0, 0, 1, 1, 1, 2, 2])
    let ramp = PlanLine([0, 0, 200, 0], heights: [0, 2])
    precondition(ramp.levels == 0...2)
    let parts = (0...2).map { ramp.stretches(at: $0) }
    precondition(parts.map(\.count) == [1, 1, 1])
    precondition(abs(parts[0][0].points.last!.x - 2) < 0.01 && abs(parts[1][0].points.last!.x - 150) < 0.01)
    precondition(parts[1][0].points.last!.x == parts[2][0].points.first!.x)
    precondition(ramp.runs.count == 20 && abs(ramp.runs.last!.height - 1.9) < 0.001)
    // It leaves the first level and comes back to it.
    precondition(PlanLine([0, 0, 50, 0, 100, 0], heights: [1, 2, 1]).stretches(at: 1).count == 2)
    precondition(PlanLine([0, 0, 0, 0, 10, 0], heights: [0, 0, 0]).points.count == 2)

    // Plus is to the right on a map where y grows downwards. A corner keeps
    // its distance from both sides.
    let corner = PlanLine([0, 0, 10, 0, 10, 10], heights: [], shift: 2)
    precondition(corner.points.map(\.place) == [CGPoint(x: 0, y: 2), CGPoint(x: 8, y: 2), CGPoint(x: 8, y: 10)])
    var steps = [CGFloat]()
    PlanLine([0, 0, 30, 0, 30, 30], heights: []).walk(from: 8, every: 24) { p, _ in steps.append(p.x + p.y) }
    precondition(steps == [8, 32, 56])

    // One pixel for each half metre.
    func paint(_ plan: FinishedPlan) -> (CGFloat, CGFloat) -> [Int] {
        let ctx = CGContext(data: nil, width: 200, height: 80, bitsPerComponent: 8, bytesPerRow: 800,
            space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
        ctx.translateBy(x: 0, y: 80)
        ctx.scaleBy(x: 2, y: -2)
        PlanPainter(ctx, zoom: 2, lane: 3.5, art: art).draw(plan)
        return { x, y in
            let at = Int(y * 2) * 800 + Int(x * 2) * 4
            return (0..<3).map { Int(ctx.data!.load(fromByteOffset: at + $0, as: UInt8.self)) }
        }
    }
    func plan(speed: Float = 50 / 3.6, heights: [Float] = [0, 0], outline: Int = 0x43d9ff,
              buildings: [AffectedBuilding] = []) -> FinishedPlan {
        let road = PlannedRoad(points: [10, 20, 90, 20], heights: heights, width: 14, speed: speed, shift: 0, backward: 2,
                               shoulder: false, sidewalk: false, strip: false, outline: UInt32(outline))
        return FinishedPlan(roads: [road], sidewalkWidth: 2, bridges: [], slips: [], turns: [], busLanes: [], ruler: [],
                            marks: [], widthBar: nil, buildings: buildings, pass: "", chips: [], level: 0)
    }
    func rgb(_ colour: Int) -> [Int] { [colour >> 16, colour >> 8 & 255, colour & 255] }
    // The surface is the colour the finished avenue has.
    let built = paint(plan())
    precondition(built(50, 18.2) == rgb(art.surface(50 / 3.6).levels[0]), "\(built(50, 18.2))")
    precondition(built(50, 39) == [0, 0, 0], "A road on the ground has no shadow")
    // One level up it has the tint of its level, a deck and a shadow.
    let raised = paint(plan(heights: [1, 1]))
    precondition(raised(50, 18.2) == rgb(art.surface(50 / 3.6).levels[1]))
    precondition(built(50, 18.2) != raised(50, 18.2))
    // Refused roads are one flat colour, whatever their speed and height.
    for heights in [[Float(0), 0], [1, 2]] {
        let no = paint(plan(speed: 120 / 3.6, heights: heights, outline: art.colours.REFUSED))
        for y in [CGFloat(14), 18.2, 20, 25] { precondition(no(50, y) == rgb(0xde4946)) }
    }
    // What stands in the way shows over the road.
    let home = AffectedBuilding(x: 50, y: 20, facing: 0, width: 8, depth: 8, effect: .removed, colour: UInt32(art.colours.REFUSED))
    let blocked = paint(plan(buildings: [home]))
    precondition(blocked(50, 18) != built(50, 18) && blocked(40, 18.2) == built(40, 18.2))
}
