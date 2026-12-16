import CoreGraphics
import Foundation

// ROADWRIGHT_VEHICLES=1 scripts/ios.sh benchmark
// Replay the same evening traffic at each scale. Only the bitmap clear,
// vehicle drawing and flush are timed, without the simulation or a sleep.
func benchmarkVehicleZoom(_ source: URL) throws {
    let town = try Town(id: UUID(), data: Data(contentsOf: source))
    _ = town.game.advance(steps: 1440)
    let frames = (0..<60).map { _ in town.game.advance(steps: 1) }
    let layer = VehicleLayer()
    let tile = town.game.map().tiles
    let fit = layer.size.width / (Double(tile[3]) * (2 * Double(tile[4]) + 1))
    let full = Camera(x: Double(tile[1]), y: Double(tile[2]), zoom: fit)
    // A busy stretch in Alderhaven. Zoom toward it from the full grid.
    let close = Camera(x: -765, y: -1700, zoom: 4)
    print("Evening", frames.first!.clock, frames.first!.vehicles, "→", frames.last!.vehicles,
        "vehicles, zoom", fit, "→", close.zoom, "load", loadAverage())

    var results = [String: Samples]()
    let views: [(String, (Double) -> Camera)] = [
        ("full", { (_: Double) in full }),
        ("close", { (_: Double) in close }),
        ("pinch", { t in
            let zoom = fit * pow(close.zoom / fit, t)
            let pan = (1 - fit / zoom) / (1 - fit / close.zoom)
            return Camera(x: full.x + (close.x - full.x) * pan,
                y: full.y + (close.y - full.y) * pan, zoom: zoom)
        }),
    ]
    for (mode, camera) in views {
        layer.draw(frames[0], camera: camera(0))
        var times = Samples()
        var cpu = Samples()
        for (tick, frame) in frames.enumerated() {
            // At Normal speed, 120 Hz gives six draws per tick.
            for step in 0..<6 {
                let progress = Double((tick * 6 + step) % 120) / 60
                let t = 1 - abs(progress - 1)
                let view = camera(t)
                let start = ContinuousClock.now
                let begin = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
                layer.draw(frame, camera: view, blend: Double(step) / 6)
                let elapsed = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - begin
                times.record(since: start)
                cpu.values.append(Double(elapsed) / 1e6)
            }
        }
        try checkDrawing(layer.context)
        results[mode] = times
        results[mode + "CPU"] = cpu
        cpu.report(mode + " CPU", budget: 1000 / 120)
        times.report(mode, budget: 1000 / 120)
        print("  over 16.67 ms", times.over(1000 / 60))
    }
    let output = URL(fileURLWithPath: CommandLine.arguments[2]).deletingLastPathComponent()
    try JSONEncoder().encode(results).write(to: output.appendingPathComponent("vehicles.json"))
}
