import Foundation

extension Session {
    var visibleReward: LevelReward? {
        bar == .play && !loading ? reward : nil
    }

    var visibleLevel: UInt32? {
        guard bar == .play, !loading, !sandbox, choices.first?.remaining != nil,
            overlay == nil, inspector.request == nil, letters.reading == nil, reward == nil
        else { return nil }
        return status?.level
    }

    func guide(_ step: NextStep, on survey: MapPaths) {
        guard !loading, survey === map, bar == .menu || bar == .play else { return }
        if bar == .menu { toggleMenu() }
        switch step {
        case .road: street()
        case .place(let model): buildings(.place(model))
        case .access: showLayer(.access)
        case .inspect(let x, let y):
            focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
            inspect(.map(x: x, y: y, reach: 1))
        case .resident(let id): inspect(.entity(id: id))
        case .locate(let x, let y): focusInspection(CGPoint(x: CGFloat(x), y: CGFloat(y)))
        case .run, .wait: play(at: speed)
        }
    }
}

extension TownProgress {
    var mapHint: String? {
        guard level <= 2, let mission, let objective else { return nil }
        if level == 1, objective.action == .run, let goal = mission.challenge, !goal.done, !goal.tally.isEmpty {
            let arrived = scenario == "river" ? " arrived" : ""
            return "\(objective.hint) · \(goal.tally)\(arrived)"
        }
        if objective.action == .run, mission.unplaced == 0, mission.completed < mission.total {
            return "\(objective.hint) · \(mission.completed)/\(mission.total) buildings"
        }
        if case .place = objective.action {
            return "\(objective.hint) · \(mission.total - mission.unplaced)/\(mission.total) placed"
        }
        return objective.hint
    }
}
