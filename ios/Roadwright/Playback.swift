// Each Rust step advances the town by 0.1 seconds (sim::world::DT).
struct Playback {
    typealias Wait = (ContinuousClock.Instant) async throws -> ContinuousClock.Instant

    private static let step = Duration.milliseconds(100)
    static let saveInterval: UInt64 = 100
    private(set) var deadline: ContinuousClock.Instant

    init(start: ContinuousClock.Instant = .now) {
        deadline = start + Self.step
    }

    static func wait(until deadline: ContinuousClock.Instant) async throws -> ContinuousClock.Instant {
        try await Task.sleep(until: deadline, tolerance: .milliseconds(2), clock: .continuous)
        return .now
    }

    mutating func steps(at now: ContinuousClock.Instant, tick: UInt64) -> UInt16 {
        // Count from the previous deadline so work and late wakeups don't slow the clock.
        // After a stall, keep at most three steps and discard the rest of the delay.
        let maxBatch = 3
        if now - deadline >= Self.step * maxBatch {
            deadline = now - Self.step * (maxBatch - 1)
        }
        // Stop at the next save. Any remaining steps are due immediately afterwards.
        let untilSave = Self.saveInterval - tick % Self.saveInterval
        var count: UInt16 = 0
        while deadline <= now && count < untilSave {
            deadline += Self.step
            count += 1
        }
        return count
    }
}
