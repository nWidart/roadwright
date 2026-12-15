import Foundation

struct Samples: Encodable {
    var values: [Double] = []

    mutating func record(since start: ContinuousClock.Instant) {
        values.append((ContinuousClock.now - start) / .milliseconds(1))
    }

    func percentile(_ percent: Int) -> Double {
        values.sorted()[(values.count * percent + 99) / 100 - 1]
    }

    func over(_ budget: Double) -> Int { values.filter { $0 > budget }.count }

    func report(_ label: String, budget: Double) {
        guard !values.isEmpty else { return }
        let times = [50, 95, 99, 100].map { String(format: "%.2f", percentile($0)) }
        print(
            "  \(label) ms, p50/p95/p99/max", times.joined(separator: "/"),
            "over", String(format: "%.2f", budget), "\(over(budget))/\(values.count)")
    }
}

struct FrameClock {
    static let period = Duration.seconds(1) / 60
    private(set) var next: ContinuousClock.Instant
    private(set) var missed = 0

    init(start: ContinuousClock.Instant) { next = start }

    mutating func advance(at now: ContinuousClock.Instant) {
        next += Self.period
        while next <= now {
            next += Self.period
            missed += 1
        }
    }
}

func peakMiB() -> Double {
    var usage = rusage()
    precondition(getrusage(RUSAGE_SELF, &usage) == 0)
    return Double(usage.ru_maxrss) / 1_048_576
}

func loadAverage() -> Double {
    var load = 0.0
    precondition(getloadavg(&load, 1) == 1)
    return load
}
