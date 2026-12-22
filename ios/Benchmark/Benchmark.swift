import CoreGraphics
import Foundation

// A phone-sized traffic layer at 3×. The Mac host has no UIKit display
// link, map background or compositor. Measure just the vehicle drawing.
struct VehicleLayer {
    let size = CGSize(width: 390, height: 844)
    let context = CGContext(
        data: nil, width: 390 * 3, height: 844 * 3, bitsPerComponent: 8, bytesPerRow: 0,
        space: CGColorSpaceCreateDeviceRGB(), bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    let art = try! FlatArt(folder: URL(fileURLWithPath: "target/mobile/MapArt"))

    func draw(_ status: Status, camera: Camera, blend: CGFloat = 1) {
        context.saveGState()
        context.scaleBy(x: 3, y: 3)
        context.clear(CGRect(origin: .zero, size: size))
        context.translateBy(x: size.width / 2, y: size.height / 2)
        context.scaleBy(x: camera.zoom, y: -camera.zoom)
        context.translateBy(x: -camera.x, y: -camera.y)
        context.setLineJoin(.round)
        FlatTraffic(context, zoom: camera.zoom, art: art)
            .draw(status, scene: nil, life: nil, blend: blend, alone: true)
        context.restoreGState()
        context.flush()
    }
}

extension Playback.Speed: Encodable {}

struct Phase: Encodable {
    let speed: Playback.Speed
    let startTick: UInt64
    let startVehicles: UInt32
    let load = loadAverage()
    var endVehicles: UInt32 = 0
    var ticks = 0
    var seconds = 0.0
    var peakResidentMiB = 0.0
    var missedRefreshes = 0
    var catchUpTicks = 0
    var openMs = 0.0
    var pausedVehicleMs = Samples()
    var vehicleMs = Samples()
    var intervalMs = Samples()
    var replayCpuMs = Samples()
    var replayWallMs = Samples()
    var singleTickMs = Samples()
    var catchUpBatchMs = Samples()
    var autosaveBatchMs = Samples()
    var mainDelayMs = Samples()
    var inputMs = Samples()

    func report() {
        let tickMs = speed.step / .milliseconds(1)
        print(
            "\(speed.name), tick \(startTick), \(startVehicles) → \(endVehicles) vehicles,",
            String(
                format: "%.2f ticks/s, %.1f MiB peak RSS, %.1f ms open, %.1f load",
                Double(ticks) / seconds, peakResidentMiB, openMs, load))
        print("  \(catchUpTicks) catch-up ticks, \(missedRefreshes) missed host refreshes")
        replayCpuMs.report("Replay tick CPU", budget: tickMs)
        replayWallMs.report("Replay tick elapsed", budget: tickMs)
        singleTickMs.report("Live single tick", budget: tickMs)
        catchUpBatchMs.report("Catch-up batch", budget: tickMs)
        autosaveBatchMs.report("Batch with autosave", budget: tickMs)
        pausedVehicleMs.report("Paused vehicle redraw", budget: 1000 / 60)
        vehicleMs.report("Live vehicle draw", budget: 1000 / 60)
        intervalMs.report("Host frame interval", budget: 1000 / 30)
        mainDelayMs.report("Cancel wake delay", budget: 50)
        inputMs.report("Cancel through worker", budget: 50)
    }
}

@main
@MainActor
struct Benchmark {
    static func main() async throws {
        checkMeasurements()
        let root = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        defer { try? FileManager.default.removeItem(at: root) }
        try FileManager.default.createDirectory(at: root, withIntermediateDirectories: true)
        let source = URL(fileURLWithPath: CommandLine.arguments[1])
        if ProcessInfo.processInfo.environment["ROADWRIGHT_PHONE_FIXTURE"] == "1" {
            // Take the same evening as VehicleZoom. Keep the warm-up off the phone.
            let town = try Town(id: UUID(), data: Data(contentsOf: source))
            let evening = town.game.advance(steps: 1440)
            let data = try town.export()
            let restored = try Town(id: UUID(), data: data).game.advance(steps: 0)
            guard restored.tick == evening.tick, restored.vehicles == evening.vehicles,
                  restored.vehicles > 0, restored.level == 100 else {
                throw BenchmarkError("Evening traffic did not survive the round trip")
            }
            print("Alderhaven", restored.clock, "tick", restored.tick, restored.vehicles, "vehicles")
            try data.write(to: URL(fileURLWithPath: CommandLine.arguments[2])
                .deletingLastPathComponent().appendingPathComponent("Alderhaven.json"), options: .atomic)
            return
        }
        if ProcessInfo.processInfo.environment["ROADWRIGHT_VEHICLES"] == "1" {
            try benchmarkVehicleZoom(source)
            return
        }
        if ProcessInfo.processInfo.environment["ROADWRIGHT_PREVIEWS"] == "1" {
            try benchmarkPreviews(source)
            return
        }
        let store = TownStore(directory: root)
        // Advance the original fixture, never a player's local slot.
        let evening = root.appendingPathComponent("evening.json")
        try prepareEvening(source).write(to: evening)
        var results: [Phase] = []
        for speed in Playback.Speed.allCases {
            for fixture in [source, evening] {
                let phase = try await play(fixture, store: store, speed: speed)
                phase.report()
                results.append(phase)
            }
        }
        let json = try JSONEncoder().encode(results)
        try json.write(to: URL(fileURLWithPath: CommandLine.arguments[2]), options: .atomic)
    }

    static func prepareEvening(_ source: URL) throws -> Data {
        let town = try Town(id: UUID(), data: Data(contentsOf: source))
        _ = town.game.advance(steps: 1300)
        return try town.export()
    }

    static func play(_ source: URL, store: TownStore, speed: Playback.Speed) async throws -> Phase {
        let session = Session(store: store)
        let opening = ContinuousClock.now
        session.load(.file(source))
        await session.waitForInput()
        guard let initial = session.status, let map = session.map else {
            throw BenchmarkError(session.error ?? "Could not open the fixture")
        }
        var result = Phase(speed: speed, startTick: initial.tick, startVehicles: initial.vehicles)
        result.openMs = (ContinuousClock.now - opening) / .milliseconds(1)
        let layer = VehicleLayer()
        let tile = map.snapshot.tiles
        let camera = Camera(
            x: Double(tile[1]), y: Double(tile[2]), zoom: layer.size.width / Double(tile[3]))
        print("  \(initial.clock), \(initial.people) people, \(map.snapshot.buildings.count / 6) buildings")
        for _ in 0..<60 {
            let start = ContinuousClock.now
            layer.draw(initial, camera: camera)
            result.pausedVehicleMs.record(since: start)
        }
        try checkDrawing(layer.context)
        session.play(at: speed)
        let start = ContinuousClock.now
        let frames = Task { @MainActor in
            var clock = FrameClock(start: start)
            var previous: ContinuousClock.Instant?
            while session.playing {
                try await Task.sleep(until: clock.next, tolerance: .zero, clock: .continuous)
                guard session.playing else { break }
                let now = ContinuousClock.now
                if let previous { result.intervalMs.values.append((now - previous) / .milliseconds(1)) }
                previous = now
                layer.draw(session.status!, camera: camera, blend: session.trafficBlend())
                result.vehicleMs.record(since: now)
                clock.advance(at: .now)
            }
            result.missedRefreshes = clock.missed
        }
        // Sample at a different frequency from ticks and refreshes. Include
        // main actor delays, the input queue and the worker round trip.
        let inputs = Task { @MainActor in
            while session.playing {
                let due = ContinuousClock.now + .milliseconds(137)
                try await Task.sleep(until: due, tolerance: .zero, clock: .continuous)
                guard session.playing else { break }
                result.mainDelayMs.record(since: due)
                session.cancelTouch()
                await session.waitForInput()
                result.inputMs.record(since: due)
            }
        }

        var last = initial.tick
        var wake: ContinuousClock.Instant?
        await session.play { deadline in
            let tick = session.status!.tick
            if let wake, tick > last {
                result.catchUpTicks += Int(tick - last) - 1
                if tick.isMultiple(of: Playback.saveInterval) {
                    result.autosaveBatchMs.record(since: wake)
                } else if tick == last + 1 {
                    result.singleTickMs.record(since: wake)
                } else {
                    result.catchUpBatchMs.record(since: wake)
                }
            }
            if tick >= initial.tick + 200 {
                session.playing = false
                throw CancellationError()
            }
            last = tick
            let now = try await Playback.wait(until: deadline)
            wake = now
            return now
        }
        result.seconds = (ContinuousClock.now - start) / .seconds(1)
        try await frames.value
        try await inputs.value
        if let error = session.error { throw BenchmarkError(error) }
        let end = session.status!
        result.endVehicles = end.vehicles
        result.ticks = Int(end.tick - initial.tick)
        result.peakResidentMiB = peakMiB()
        guard result.ticks == 200, result.autosaveBatchMs.values.count == 2, session.saved,
            !result.inputMs.values.isEmpty, !result.intervalMs.values.isEmpty,
            let saved = try store.resume(), saved.game.advance(steps: 0).tick == end.tick
        else { throw BenchmarkError("Incomplete samples or autosave") }
        // Repeat these exact ticks without the UI, saves or sleeps. CPU
        // time excludes time the OS spent running other threads instead.
        let replay = try Town(id: UUID(), data: Data(contentsOf: source))
        for _ in 0..<result.ticks {
            let time = ContinuousClock.now
            let cpu = clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID)
            _ = replay.game.advance(steps: 1)
            result.replayCpuMs.values.append(
                Double(clock_gettime_nsec_np(CLOCK_THREAD_CPUTIME_ID) - cpu) / 1e6)
            result.replayWallMs.record(since: time)
        }
        guard replay.game.save() == saved.game.save() else {
            throw BenchmarkError("The live autosave and replay disagree")
        }
        return result
    }
}

struct BenchmarkError: Error {
    let message: String
    init(_ message: String) { self.message = message }
}
