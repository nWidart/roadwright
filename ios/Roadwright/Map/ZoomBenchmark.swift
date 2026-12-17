#if ZOOM_BENCHMARK
import UIKit

// Run in the real play screen. Keep the same camera samples on slow frames
// so both builds have to paint the same views, including the whole town.
@MainActor
final class ZoomBenchmark {
    struct Frame: Encodable {
        var zoom = 0.0
        var cameraMs = 0.0
        var updates = 0
        var draws = 0
        var staticMs = 0.0
        var drawMs = 0.0
        var cpuMs = 0.0
        var intervalMs = 0.0
        var scheduledMs = 0.0
        var vehicles: UInt32 = 0
        var tick: UInt64 = 0
        var trafficDraws = 0
        var trafficMs = 0.0
        var trafficCpuMs = 0.0
    }

    struct Sweep: Encodable {
        let name: String
        let playing: Bool
        let clock: String
        let tick: UInt64
        let buildings: Int
        let roads: Int
        let trees: Int
        var peakMiB = 0.0
        var frames: [Frame] = []
    }

    static var frame = Frame()
    private var wake: CheckedContinuation<Void, Never>?

    @objc private func step(_ link: CADisplayLink) {
        Self.frame.scheduledMs = (link.targetTimestamp - link.timestamp) * 1000
        wake?.resume()
        wake = nil
    }

    func next() async {
        await withCheckedContinuation { wake = $0 }
    }

    private func focus(_ lots: [Float]) -> CGPoint {
        let points = stride(from: 0, to: lots.count, by: 6).map { lots.point($0) }
        // Break ties the same way on every launch.
        let blocks = Dictionary(grouping: points) { p in
            "\(floor(p.x / 180)),\(floor(p.y / 180))"
        }
        let block = blocks.keys.sorted().max { blocks[$0]!.count < blocks[$1]!.count }
        return block.map { blocks[$0]![0] } ?? CGPoint(x: 250, y: 400)
    }

    func run(_ session: Session) async throws {
        precondition(!GameAudio.enabled && Bundle.main.bundleIdentifier!.hasPrefix("local.zoom."))
        let link = CADisplayLink(target: self, selector: #selector(step))
        link.preferredFrameRateRange = CAFrameRateRange(minimum: 60, maximum: 120, preferred: 120)
        link.add(to: .main, forMode: .common)
        defer { link.invalidate() }
        #if targetEnvironment(simulator)
        let report = URL.documentsDirectory.appendingPathComponent("zoom.json")
        var results: [Sweep] = []
        try JSONEncoder().encode(results).write(to: report, options: .atomic)
        for name in ["River", "level-100"] {
            let url = Bundle.main.url(forResource: name, withExtension: "json")!
            session.load(.file(url))
            await session.waitForInput()
            guard let map = session.map, let status = session.status else { throw TownError.damaged }
            let lots = map.snapshot.buildings
            let focus = focus(lots)
            for playing in [false, true] {
                session.camera = Camera(x: focus.x, y: focus.y, zoom: 2)
                if playing { session.play(at: .normal) }
                for _ in 0..<12 { await next() }
                var sweep = Sweep(name: name, playing: playing, clock: status.clock, tick: status.tick,
                                  buildings: lots.count / 6, roads: map.roads.count, trees: map.snapshot.trees.count / 3)
                var last = CACurrentMediaTime()
                for index in 1...120 {
                    Self.frame = Frame()
                    let progress = 1 - abs(Double(index % 60) / 30 - 1)
                    let zoom = 2 * pow(0.03 / 2, progress)
                    let start = CACurrentMediaTime()
                    let camera = session.camera!
                    session.camera = camera.zoomed(by: zoom / camera.zoom, at: .zero, center: .zero)
                    Self.frame.cameraMs = (CACurrentMediaTime() - start) * 1000
                    Self.frame.zoom = zoom
                    await next()
                    let now = CACurrentMediaTime()
                    Self.frame.intervalMs = (now - last) * 1000
                    last = now
                    Self.frame.tick = session.status!.tick
                    Self.frame.vehicles = session.status!.vehicles
                    sweep.frames.append(Self.frame)
                }
                session.playing = false
                var usage = rusage()
                getrusage(RUSAGE_SELF, &usage)
                sweep.peakMiB = Double(usage.ru_maxrss) / 1_048_576
                results.append(sweep)
                try JSONEncoder().encode(results).write(to: report, options: .atomic)
            }
        }
        #else
        try await runPhone(session, link: link)
        #endif
    }
}
#endif
