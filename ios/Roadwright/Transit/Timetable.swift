import Foundation

extension BusDraft {
    // Match the web timetable. Times in this view are minutes on the town clock.
    func departures(_ plan: BusPlan, offset: Double) -> [Double] {
        let hours = periods.isEmpty ? [[0, fleet]] : periods
        var ready = Array(repeating: 0.0, count: peak)
        var last = -Double.infinity
        var trips = [Double]()
        for (index, period) in hours.enumerated() where period[1] > 0 {
            let count = period[1]
            let gap = max(plan.seconds / Double(count), Double(interval)) * 6
            let end = index + 1 < hours.count ? hours[index + 1][0] : hours[0][0] + 24
            while let first = ready.prefix(count).min() {
                let t = max(Double(period[0] * 60), last + gap, first)
                guard t < Double(end * 60), let bus = ready.firstIndex(where: { $0 <= t }) else { break }
                ready[bus] = t + plan.seconds * 6
                last = t
                let turn = t + offset * 6
                // A bus withdrawn before the turnaround skips the return trip.
                if hours.allSatisfy({ row in
                    let boundary = Double(row[0] * 60)
                    let next = boundary + 1440 * (1 + floor((t - boundary) / 1440))
                    return bus < row[1] || turn < next
                }) { trips.append(turn) }
            }
        }
        return trips
    }

    mutating func matchDemand(_ demand: [Int], seconds: Double) {
        guard let high = demand.max(), high > 0, !periods.isEmpty else { return }
        let limit = min(max(1, peak), Int(ceil(seconds / Double(interval))))
        var weights = Array(repeating: 0, count: periods.count)
        for (hour, value) in demand.enumerated() {
            let i = periods.lastIndex { $0[0] <= hour } ?? periods.count - 1
            weights[i] = max(weights[i], value)
        }
        for i in periods.indices {
            periods[i][1] = max(1, (weights[i] * limit + high - 1) / high)
        }
    }
}
