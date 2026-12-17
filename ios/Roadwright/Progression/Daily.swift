import Foundation

extension DayResult {
    var attendance: String {
        if workers == 0 { return "Nobody had a shift" }
        return "\(onTime) of \(workers) \(workers == 1 ? "worker" : "workers") on time"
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

    func guide(_ step: NextStep, on survey: MapPaths) {
        guard !loading, !playing, bar == .menu, survey === map else { return }
        toggleMenu()
        switch step {
        case .road: street()
        case .place(let model): buildings(.place(model))
        case .access: showLayer(.access)
        case .inspect(let x, let y):
            focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
            inspect(.map(x: x, y: y, reach: 1))
        case .resident(let id): inspect(.entity(id: id))
        case .locate(let x, let y): focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
        case .wait: break
        }
    }
}
