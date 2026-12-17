import Foundation

struct Playback: Equatable {
    typealias Wait = (ContinuousClock.Instant) async throws -> ContinuousClock.Instant

    // Match the web clock. Each Rust tick still simulates 100 ms.
    enum Speed: Int, CaseIterable {
        case normal = 2, fast = 4, fastest = 8

        var step: Duration { .milliseconds(100) / rawValue }

        var next: Speed {
            switch self {
            case .normal: .fast
            case .fast: .fastest
            case .fastest: .normal
            }
        }

        var name: String {
            switch self {
            case .normal: "Normal"
            case .fast: "Fast"
            case .fastest: "Fastest"
            }
        }
    }

    static let saveInterval: UInt64 = 100
    private(set) var speed: Speed
    private(set) var deadline: ContinuousClock.Instant

    init(start: ContinuousClock.Instant = .now, speed: Speed = .normal) {
        self.speed = speed
        deadline = start + speed.step
    }

    // Keep the part of the current tick already played at the old speed.
    mutating func changeSpeed(to speed: Speed, at now: ContinuousClock.Instant = .now) {
        let remaining = max(0, (deadline - now) / self.speed.step)
        self.speed = speed
        deadline = now + speed.step * remaining
    }

    // Draw the last completed step until the next is due. Never predict
    // motion past the end of a step if the worker is busy.
    static func blend(
        at now: ContinuousClock.Instant, until deadline: ContinuousClock.Instant?, speed: Speed = .normal
    ) -> CGFloat {
        guard let deadline else { return 1 }
        return max(0, min(1, 1 - (deadline - now) / speed.step))
    }

    static func wait(until deadline: ContinuousClock.Instant) async throws -> ContinuousClock.Instant {
        try await Task.sleep(until: deadline, tolerance: .milliseconds(2), clock: .continuous)
        return .now
    }

    mutating func steps(at now: ContinuousClock.Instant, tick: UInt64) -> UInt16 {
        // Count from the previous deadline so work and late wakeups don't slow the clock.
        // After a stall, keep at most three steps and discard the rest of the delay.
        let step = speed.step
        let maxBatch = 3
        if now - deadline >= step * maxBatch {
            deadline = now - step * (maxBatch - 1)
        }
        // Stop at the next save. Any remaining steps are due immediately afterwards.
        let untilSave = Self.saveInterval - tick % Self.saveInterval
        var count: UInt16 = 0
        while deadline <= now && count < untilSave {
            deadline += step
            count += 1
        }
        return count
    }
}

extension Session {
    func trafficBlend(at now: ContinuousClock.Instant = .now) -> CGFloat {
        Playback.blend(at: now, until: trafficDeadline, speed: speed)
    }
}
