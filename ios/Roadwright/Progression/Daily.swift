import Foundation

extension DayResult {
    var attendance: String {
        if workers == 0 { return "Nobody had a shift" }
        return "\(onTime) of \(workers) \(workers == 1 ? "worker" : "workers") on time that day"
    }

    var payment: String {
        // Upkeep already excludes the part covered by repair relief.
        guard earned > 0 else { return "Free build · No payment" }
        let net = dollars(Int(earned) - Int(upkeep))
        return upkeep == 0 ? net + " at midnight" : net + " after $\(upkeep.formatted()) upkeep"
    }
}

extension JunctionDelay {
    var words: String {
        let cars = Int((Double(lost) / 60).rounded())
        return "\(cars) \(cars == 1 ? "car" : "cars") held up"
    }
}

// Read only the extra lines the web day card shows. Older saves can lack either.
private struct DayExtras: Decodable {
    struct Bill: Decodable { let relief: Int }
    let midnight: Bill?
    let last: Accounts.Activity?

    var summary: String {
        var lines: [String] = []
        if let relief = midnight?.relief, relief > 0 {
            lines.append("Repair relief " + dollars(relief, signed: false))
        }
        if let last, last.fares != 0 || last.funding != 0 || last.costs != 0 {
            lines.append("Buses " + dollars(last.fares + last.funding - last.costs))
        }
        return lines.joined(separator: " · ")
    }
}

struct DailyNotice: Identifiable {
    let id = UUID()
    let result: DayResult
    let extra: String
    let revision: UInt32
    let worst: JunctionDelay?
    var remaining: Duration = .seconds(15)
    var announced = false

    init(_ report: Midnight, finances: String) {
        result = report.result
        worst = report.worst
        revision = report.revision
        extra = (try? JSONDecoder().decode(DayExtras.self, from: Data(finances.utf8)))?.summary ?? ""
    }
}

extension Session {
    var visibleDay: DailyNotice? {
        guard !loading, bar == .play, reward == nil, inspector.request == nil else { return nil }
        return daily
    }

    // A cancelled timer may finish after a menu, reward or town change.
    func passDay(_ elapsed: Duration, id: UUID) {
        guard let notice = daily, notice.id == id else { return }
        if elapsed >= notice.remaining {
            daily = nil
        } else {
            daily?.remaining -= elapsed
        }
    }

    func locateWorst(_ notice: DailyNotice) {
        guard visibleDay?.id == notice.id, notice.revision == map?.snapshot.revision,
            let worst = notice.worst else { return }
        focusInspection(CGPoint(x: CGFloat(worst.x), y: CGFloat(worst.y)))
        daily = nil
    }
}

enum CommuteFeedback {
    case waiting, showing(CommuteSample), dismissed

    func needsSample(from previous: UInt64, to tick: UInt64) -> Bool {
        // Edits send a zero-step frame. Stop polling after dismissal.
        if previous == tick { return true }
        if case .dismissed = self { return false }
        return previous / 60 != tick / 60
    }

    mutating func receive(_ sample: CommuteSample?) {
        // A fresh comparison has no matches until someone repeats a trip.
        guard let sample else { self = .waiting; return }
        if case .dismissed = self { return }
        self = sample.count >= 3 ? .showing(sample) : .waiting
    }
}

extension Session {
    var visibleCommutes: CommuteSample? {
        guard case .showing(let sample) = commutes, !loading, bar == .play,
            reward == nil, daily == nil, inspector.request == nil, letters.reading == nil,
            overlay == nil, !planningAreas, junction.panel == nil else { return nil }
        return sample
    }
}

extension CommuteSample {
    var averages: String {
        let seconds = FloatingPointFormatStyle<Float>().precision(.fractionLength(1))
        return "Average \(before.formatted(seconds)) s before · \(after.formatted(seconds)) s after"
    }
}
