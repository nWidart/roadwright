#if ZOOM_BENCHMARK && !targetEnvironment(simulator)
import UIKit
import os

extension ZoomBenchmark {
    private struct Trial: Encodable {
        let view: String
        let playing: Bool
        let tick: UInt64
        let width, height: CGFloat
        let maximumHz: Int
        let thermal = ProcessInfo.processInfo.thermalState.rawValue
        let lowPower = ProcessInfo.processInfo.isLowPowerModeEnabled
        var endThermal = 0
        var endLowPower = false
        var endTick: UInt64 = 0
        var frames: [Frame] = []
    }

    // Follow the same busy road and full grid as the host vehicle benchmark.
    // Keep each camera step even when the previous one took too long.
    private func camera(_ index: Int, full: Camera) -> Camera {
        let progress = 1 - abs(Double(index % 60) / 30 - 1)
        let zoom = full.zoom * pow(4 / full.zoom, progress)
        let pan = (1 - full.zoom / zoom) / (1 - full.zoom / 4)
        return Camera(x: full.x + (-765 - full.x) * pan,
                      y: full.y + (-1700 - full.y) * pan, zoom: zoom)
    }

    func runPhone(_ session: Session, link: CADisplayLink) async throws {
        let process = ProcessInfo.processInfo
        let log = OSLog(subsystem: "local.zoom", category: .pointsOfInterest)
        let report = URL.documentsDirectory.appendingPathComponent("phone.json")
        let fixture = Bundle.main.url(forResource: "Alderhaven", withExtension: "json")!
        var results: [Trial] = []
        try JSONEncoder().encode(results).write(to: report, options: .atomic)
        defer { session.playing = false }
        for view in ["close", "full", "zoom"] {
            session.load(.file(fixture))
            await session.waitForInput()
            guard session.error == nil, let map = session.map, session.status?.level == 100,
                  let scene = UIApplication.shared.connectedScenes.first as? UIWindowScene
            else { throw TownError.damaged }
            let size = scene.coordinateSpace.bounds.size
            let maximum = scene.screen.maximumFramesPerSecond
            link.preferredFrameRateRange = TrafficRefresh.range(maximum: maximum,
                lowPower: process.isLowPowerModeEnabled, thermal: process.thermalState)
            let tile = map.snapshot.tiles
            let fit = min(size.width, size.height) / (Double(tile[3]) * (2 * Double(tile[4]) + 1))
            let full = Camera(x: Double(tile[1]), y: Double(tile[2]), zoom: max(0.03, fit))
            session.camera = view == "close" ? camera(30, full: full) : full
            for playing in [false, true] {
                for _ in 0..<30 { await next() }
                guard scene.activationState == .foregroundActive else { return }
                var trial = Trial(view: view, playing: playing, tick: session.status!.tick,
                                  width: size.width, height: size.height, maximumHz: maximum)
                trial.frames.reserveCapacity(240)
                let id = OSSignpostID(log: log)
                os_signpost(.begin, log: log, name: "Alderhaven", signpostID: id,
                            "%{public}@ playing=%d", view as NSString, playing ? 1 : 0)
                var last = CACurrentMediaTime()
                if playing { session.play(at: .normal) }
                for index in 1...240 {
                    Self.frame = Frame()
                    if view == "zoom" {
                        let start = CACurrentMediaTime()
                        session.camera = camera(index, full: full)
                        Self.frame.cameraMs = (CACurrentMediaTime() - start) * 1000
                    }
                    Self.frame.zoom = session.camera!.zoom
                    await next()
                    let now = CACurrentMediaTime()
                    Self.frame.intervalMs = (now - last) * 1000
                    last = now
                    guard session.playing == playing, scene.activationState == .foregroundActive,
                          scene.coordinateSpace.bounds.size == size else { return }
                    Self.frame.tick = session.status!.tick
                    Self.frame.vehicles = session.status!.vehicles
                    trial.frames.append(Self.frame)
                }
                os_signpost(.end, log: log, name: "Alderhaven", signpostID: id)
                trial.endTick = session.status!.tick
                trial.endThermal = process.thermalState.rawValue
                trial.endLowPower = process.isLowPowerModeEnabled
                session.playing = false
                await session.waitForInput()
                results.append(trial)
                try JSONEncoder().encode(results).write(to: report, options: .atomic)
            }
        }
    }
}
#endif
