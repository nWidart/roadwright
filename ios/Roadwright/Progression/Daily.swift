import Foundation

extension JunctionDelay {
    var words: String {
        let cars = Int((Double(lost) / 60).rounded())
        return "\(cars) \(cars == 1 ? "car" : "cars") held up"
    }
}

struct DailyNotice: Identifiable {
    let id = UUID()
    let report: DayReport
    let revision: UInt32
    var remaining: Duration = .seconds(15)
    var announced = false

    init?(_ midnight: Midnight) {
        guard let report = midnight.report else { return nil }
        self.report = report
        revision = midnight.revision
    }

    // A junction can be gone after an edit. The road report never is.
    func note(at revision: UInt32?) -> DayNote? {
        if case .junction = report.note?.link, revision != self.revision { return nil }
        return report.note
    }
}

extension DayNote {
    var hint: String {
        switch link {
        case .junction: "Show on the map"
        case .roadReport: "Show road report"
        }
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

    // Put the card away and go where its last line leads. Say whether that is
    // the road report, which the town overview shows.
    func followDay(_ notice: DailyNotice) -> Bool {
        guard visibleDay?.id == notice.id, let note = notice.note(at: map?.snapshot.revision) else { return false }
        daily = nil
        guard case .junction(let x, let y) = note.link else { return true }
        focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
        return false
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
        // A fresh comparison has no matches until someone repeats a trip. An
        // older town then gives no sample, a numbered town one that counts 0.
        guard let sample, sample.count > 0 else { self = .waiting; return }
        if case .dismissed = self { return }
        self = sample.count >= 3 ? .showing(sample) : .waiting
    }
}

extension RoadRepair {
    // The banner on the map compares the same people as the road report.
    var sample: CommuteSample {
        CommuteSample(count: matched, before: before, after: after, faster: faster)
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
