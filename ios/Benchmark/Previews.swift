import CoreGraphics
import Foundation

// ROADWRIGHT_PREVIEWS=1 scripts/ios.sh benchmark
// One step of a road preview in the largest town, as a finger drags it: what
// Rust plans on the worker, and what the map then draws on the main thread,
// once for the map and once for the lens.
func benchmarkPreviews(_ source: URL) throws {
    let town = try Town(id: UUID(), data: Data(contentsOf: source))
    let game = town.game, layer = VehicleLayer()
    let lane = CGFloat(MapPaths(game.map()).snapshot.laneWidth)
    var middle = CGPoint.zero
    print("Previews in", source.lastPathComponent, "load", loadAverage())

    func measure(_ name: String, zoom: CGFloat, open: Bool = true, _ step: (Float, Float, Int) -> FinishedPlan?) throws {
        var rust = Samples(), draw = Samples()
        var roads = 0
        // The first open place, so that this times a plan the player may build.
        let spots = (0..<1600).map { (i: Int) -> CGPoint in CGPoint(x: Double(60 * (i % 40) - 2600), y: Double(60 * (i / 40) - 1700)) }
        guard let spot = spots.first(where: { p in
            !open || [0, 60, 119].allSatisfy { i in
                step(Float(p.x), Float(p.y), i)?.roads.allSatisfy { $0.outline == 0x43d9ff } == true
            }
        }) else { throw BenchmarkError("No open place for \(name)") }
        middle = spot
        let x = Float(spot.x), y = Float(spot.y)
        for i in 0..<120 {
            let start = ContinuousClock.now
            let plan = step(x, y, i)
            rust.record(since: start)
            guard let plan else { continue }
            roads = max(roads, plan.roads.count)
            let drawn = ContinuousClock.now
            for lens in [false, true] {
                let ctx = layer.context
                ctx.saveGState()
                if lens {
                    ctx.addEllipse(in: CGRect(x: 60, y: 60, width: 504, height: 504))
                    ctx.clip()
                }
                let scale = zoom * (lens ? 1.8 : 1)
                ctx.scaleBy(x: 3, y: 3)
                ctx.translateBy(x: layer.size.width / 2, y: layer.size.height / 2)
                ctx.scaleBy(x: scale, y: -scale)
                ctx.translateBy(x: -middle.x, y: -middle.y)
                PlanPainter(ctx, zoom: scale, lane: lane, art: layer.art).draw(plan)
                ctx.restoreGState()
            }
            layer.context.flush()
            draw.record(since: drawn)
        }
        guard !draw.values.isEmpty else { throw BenchmarkError("No preview of \(name)") }
        print(name, "\(draw.values.count) plans, \(roads) roads at most")
        rust.report("Plan in Rust", budget: 1000 / 60)
        draw.report("Draw the plan", budget: 1000 / 120)
    }

    game.unlockTools()
    let choices = roadCatalogue()
    for (name, choice, paired, level) in [
        ("Street", choices[0], false, Int32(0)),
        ("Ramp to level 2", choices.first { $0.backward > 0 && $0.forward > 1 }!, false, 2),
        ("Divided highway", choices.first(where: \.divided)!, true, 0),
    ] {
        _ = game.selectRoad(index: choice.index, paired: paired)
        let options = StreetOptions(level: level, assisted: true, shortTurn: false, radius: nil, flipped: false, slipLane: true, busLanes: 0)
        try measure(name, zoom: 1.6) { x, y, i in
            game.planStreet(start: StreetStart(x: x, y: y, level: 0), x: x + Float(i % 12), y: y - 100 - Float(i), reach: 12, shape: .automatic, options: options)?.finished
        }
    }
    _ = game.selectRoad(index: choices[0].index, paired: false)
    try measure("Grid", zoom: 0.5) { x, y, i in
        game.changeRoad(edit: .grid(a: x, b: y, x: x + 300, y: y, farX: x + 300, farY: y + 100 + Float(i), block: 64), reach: 12, commit: false)?.finished
    }
    let layouts = layoutCatalogue()
    for choice in [layouts.first { !$0.interchange }!, layouts.last(where: \.interchange)!] {
        try measure(choice.name, zoom: 0.5) { x, y, i in
            game.previewLayout(index: choice.index, x: x + Float(i) / 10, y: y, reach: 12, angle: Float(i) / 400)?.finished
        }
    }
    let copy = game.previewClipboard(target: .box(ax: -2000, ay: -900, bx: -1600, by: -400, roads: true, buildings: true))
    if let copy, copy.allowed, game.takeArea(id: copy.id, cut: false) {
        // Too many buildings for the town to add, so this one is refused.
        try measure("Paste", zoom: 0.5, open: false) { x, y, i in
            game.previewClipboard(target: .paste(x: x + Float(i) / 10, y: y))?.finished
        }
    }
}
